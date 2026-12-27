//! Testes com conexões TLS de verdade, só em 127.0.0.1.

use deck_core::{Config, Kind, Step};
use deck_server::{Host, Server, INVITE_TTL};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_rustls::rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{ClientConfig, DigitallySignedStruct, Error, SignatureScheme};
use tokio_rustls::{client::TlsStream, TlsConnector};
use tokio_tungstenite::{client_async, tungstenite::Message, WebSocketStream};

struct Fake {
    config: Config,
    calls: Mutex<Vec<String>>,
}

impl Host for Fake {
    fn config(&self) -> Config {
        self.config.clone()
    }
    fn watch(&self, _: &str, page: Option<&str>) {
        self.calls.lock().unwrap().push(format!("página {page:?}"));
    }
    fn press(&self, _: &str, item: &str, hold: bool) -> Result<(), String> {
        self.config.item(item).ok_or("Esta tecla não existe mais")?;
        self.calls.lock().unwrap().push(format!("{item} {hold}"));
        Ok(())
    }
    fn set_level(&self, item: &str, value: f32) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!("{item} {value}"));
        Ok(())
    }
    fn image(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
    fn changed(&self) {}
}

/// Aceita qualquer certificado: aqui o alvo do teste é o servidor.
#[derive(Debug)]
struct AnyCert;

impl ServerCertVerifier for AnyCert {
    fn verify_server_cert(&self, _: &CertificateDer, _: &[CertificateDer], _: &ServerName, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ECDSA_NISTP256_SHA256]
    }
}

type Ws = WebSocketStream<TlsStream<TcpStream>>;

async fn connect(port: u16, hello: Value) -> Ws {
    let tls = ClientConfig::builder().dangerous().with_custom_certificate_verifier(Arc::new(AnyCert)).with_no_client_auth();
    let tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await.unwrap();
    let tls = TlsConnector::from(Arc::new(tls)).connect("deck.local".try_into().unwrap(), tcp).await.unwrap();
    let (mut ws, _) = client_async("wss://deck.local/", tls).await.unwrap();
    ws.send(Message::text(hello.to_string())).await.unwrap();
    ws
}

/// Próxima mensagem JSON, ou `None` se a conexão fechou.
async fn next(ws: &mut Ws) -> Option<Value> {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("sem resposta") {
            Some(Ok(Message::Text(t))) => return serde_json::from_str(&t).ok(),
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return None,
            _ => {}
        }
    }
}

fn setup() -> (Server, Arc<Fake>, PathBuf) {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("deck-server-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    let fake = Arc::new(Fake { config: Config::default(), calls: Mutex::default() });
    let server = Server::open(&dir, Ipv4Addr::LOCALHOST, tokio::runtime::Handle::current(), fake.clone()).unwrap();
    (server, fake, dir)
}

/// Desfaz o texto do QR code como o aparelho faz e devolve o código.
fn code(invite: &str) -> String {
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0);
    for c in invite.strip_prefix("DECK1").unwrap().bytes() {
        let v = if c.is_ascii_uppercase() { c - b'A' } else { c - b'2' + 26 };
        acc = (acc << 5 | v as u32) & 0xffff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    assert_eq!(out.len(), 21);
    out[16..].iter().map(|b| format!("{b:02x}")).collect()
}

async fn pair(server: &Server) -> (Ws, String, String) {
    let code = code(&server.invite(INVITE_TTL).unwrap());
    let mut ws = connect(server.port().unwrap(), json!({ "t": "pair", "code": code, "name": "Tablet" })).await;
    let r = next(&mut ws).await.unwrap();
    assert_eq!(r["t"], "paired");
    (ws, r["id"].as_str().unwrap().into(), r["key"].as_str().unwrap().into())
}

#[tokio::test(flavor = "multi_thread")]
async fn sem_aparelho_nem_convite_a_porta_fica_fechada() {
    let (server, ..) = setup();
    assert!(server.port().is_none());
    server.invite(INVITE_TTL).unwrap();
    assert!(server.port().is_some());
    server.cancel_invite();
    assert!(server.port().is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn pareia_reconecta_e_aciona() {
    let (server, fake, dir) = setup();
    let (mut ws, id, key) = pair(&server).await;
    assert_eq!(next(&mut ws).await.unwrap()["profile"]["name"], "Principal");
    assert!(!server.inviting(), "o convite é de uso único");
    drop(ws);

    let saved = std::fs::read_to_string(dir.join("devices.json")).unwrap();
    assert!(!saved.contains(&key), "a chave não pode ficar no disco");

    let mut ws = connect(server.port().unwrap(), json!({ "t": "auth", "id": id, "key": key })).await;
    assert_eq!(next(&mut ws).await.unwrap()["t"], "config");
    ws.send(Message::text(json!({ "t": "page", "id": "home" }).to_string())).await.unwrap();
    ws.send(Message::text(json!({ "t": "press", "id": "k-files", "hold": false }).to_string())).await.unwrap();
    ws.send(Message::text(json!({ "t": "press", "id": "sumiu", "hold": false }).to_string())).await.unwrap();
    let r = next(&mut ws).await.unwrap();
    assert_eq!((r["state"].as_str(), r["item"].as_str()), (Some("failed"), Some("sumiu")));
    let calls = || fake.calls.lock().unwrap().clone();
    let gone = "página None".to_string();
    let seen: Vec<_> = calls().into_iter().filter(|c| *c != gone).collect();
    assert_eq!(seen, ["página Some(\"home\")", "k-files false"]);

    drop(ws);
    for _ in 0..200 {
        if calls().last() == Some(&gone) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("a saída do aparelho não foi avisada: {:?}", calls());
}

#[tokio::test(flavor = "multi_thread")]
async fn cinco_codigos_errados_encerram_o_convite() {
    let (server, ..) = setup();
    let good = code(&server.invite(INVITE_TTL).unwrap());
    let port = server.port().unwrap();
    for _ in 0..5 {
        let mut ws = connect(port, json!({ "t": "pair", "code": "0000000000", "name": "x" })).await;
        assert_eq!(next(&mut ws).await.unwrap()["t"], "denied");
    }
    let mut ws = connect(port, json!({ "t": "pair", "code": good, "name": "x" })).await;
    assert_eq!(next(&mut ws).await.unwrap()["t"], "denied");
    assert!(server.devices().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn convite_expira_e_fecha_a_porta() {
    let (server, ..) = setup();
    server.invite(Duration::from_millis(50)).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!server.inviting() && server.port().is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn chave_errada_e_recusada() {
    let (server, ..) = setup();
    let (_ws, id, _) = pair(&server).await;
    let mut ws = connect(server.port().unwrap(), json!({ "t": "auth", "id": id, "key": "x" })).await;
    assert_eq!(next(&mut ws).await.unwrap()["t"], "denied");
    // Sem se identificar, nenhuma outra mensagem é aceita.
    let mut ws = connect(server.port().unwrap(), json!({ "t": "press", "id": "k-files", "hold": false })).await;
    assert_eq!(next(&mut ws).await.unwrap()["t"], "denied");
}

#[tokio::test(flavor = "multi_thread")]
async fn revogar_derruba_na_hora_e_impede_a_volta() {
    let (server, ..) = setup();
    let (mut ws, id, key) = pair(&server).await;
    next(&mut ws).await;
    let port = server.port().unwrap();
    server.revoke(&id).unwrap();
    assert_eq!(next(&mut ws).await.unwrap()["t"], "denied");
    assert!(next(&mut ws).await.is_none());
    let mut ws = connect(port, json!({ "t": "auth", "id": id, "key": key })).await;
    assert_eq!(next(&mut ws).await.unwrap()["t"], "denied");
    // Era o último aparelho: a porta fecha de verdade, não só no registro interno.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(server.port().is_none());
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn o_perfil_enviado_nao_revela_o_que_a_tecla_faz() {
    let (_, fake, dir) = setup();
    let mut config = fake.config.clone();
    config.profiles[0].pages[0].items[0].kind =
        Kind::Button { tap: vec![Step::Text { text: "segredo".into() }], hold: vec![Step::Open { target: "secreto.exe".into(), args: "".into() }], alt: vec![] };
    let host = Arc::new(Fake { config, calls: Mutex::default() });
    let server = Server::open(&dir, Ipv4Addr::LOCALHOST, tokio::runtime::Handle::current(), host).unwrap();
    let (mut ws, ..) = pair(&server).await;
    let sent = next(&mut ws).await.unwrap();
    let text = sent.to_string();
    assert!(!text.contains("segredo") && !text.contains("secreto") && !text.contains("notepad"));
    assert_eq!(sent["profile"]["pages"][0]["items"][0]["hold"], true);
}
