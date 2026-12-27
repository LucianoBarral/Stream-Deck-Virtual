//! Conexão com os aparelhos: pareamento, WebSocket com TLS e envio de estado.

mod devices;
mod view;

use base64::prelude::{Engine, BASE64_STANDARD};
use deck_core::Config;
use devices::{hex, random, Devices, Identity};
use futures_util::{SinkExt, StreamExt};
use mdns_sd::{ServiceDaemon, ServiceInfo};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinHandle;
use tokio::time::{sleep, sleep_until, timeout, Instant};
use tokio_rustls::rustls::crypto::ring;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::accept_async_with_config;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

pub const INVITE_TTL: Duration = Duration::from_secs(120);
const FIRST_PORT: u16 = 47811;
const SERVICE: &str = "_deckv._tcp.local.";
const MAX_TRIES: u8 = 5;
const HELLO_LIMIT: Duration = Duration::from_secs(5);
/// O aparelho manda ping a cada 10 s. Sem notícias por mais que isto, a conexão morreu.
const SILENCE_LIMIT: Duration = Duration::from_secs(30);

/// O que o app precisa oferecer aos aparelhos.
pub trait Host: Send + Sync + 'static {
    fn config(&self) -> Config;
    /// Página que o aparelho mostra, ou `None` quando ele sai.
    fn watch(&self, device: &str, page: Option<&str>);
    fn press(&self, device: &str, item: &str, hold: bool) -> Result<(), String>;
    fn set_level(&self, item: &str, value: f32) -> Result<(), String>;
    fn image(&self, hash: &str) -> Option<Vec<u8>>;
    /// A lista de aparelhos ou o convite mudou.
    fn changed(&self);
}

#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum FromDevice {
    Pair { code: String, name: String },
    Auth { id: String, key: String },
    Press { id: String, hold: bool },
    Level { id: String, value: f32 },
    Image { hash: String },
    Page { id: String },
}

#[derive(Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub online: bool,
}

struct Pairing {
    code: String,
    until: Instant,
    tries: u8,
}

struct Conn {
    device: String,
    tx: mpsc::Sender<String>,
}

struct Listening {
    port: u16,
    task: JoinHandle<()>,
    mdns: Option<ServiceDaemon>,
}

struct Inner {
    host: Arc<dyn Host>,
    rt: Handle,
    bind: Ipv4Addr,
    tls: TlsAcceptor,
    fingerprint: [u8; 32],
    devices: Devices,
    conns: Mutex<HashMap<u64, Conn>>,
    pairing: Mutex<Option<Pairing>>,
    listening: Mutex<Option<Listening>>,
    next: AtomicU64,
}

#[derive(Clone)]
pub struct Server(Arc<Inner>);

impl Server {
    /// Só começa a escutar a rede se já existe um aparelho pareado.
    pub fn open(dir: &Path, bind: Ipv4Addr, rt: Handle, host: Arc<dyn Host>) -> Result<Self, String> {
        let (cert, key) = Identity::load(dir)?.der()?;
        let fingerprint = Sha256::digest(&cert).into();
        // O aviso é sobre algoritmos pós-quânticos. O `ring` basta para a rede local e é bem menor que a alternativa.
        #[allow(deprecated)]
        let tls = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from(cert)], PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key)))
            .map_err(|e| e.to_string())?;
        let server = Server(Arc::new(Inner {
            host,
            rt,
            bind,
            tls: TlsAcceptor::from(Arc::new(tls)),
            fingerprint,
            devices: Devices::load(dir),
            conns: Mutex::default(),
            pairing: Mutex::default(),
            listening: Mutex::default(),
            next: AtomicU64::new(1),
        }));
        if !server.0.devices.all().is_empty() {
            server.listen()?;
        }
        Ok(server)
    }

    pub fn port(&self) -> Option<u16> {
        self.0.listening.lock().unwrap().as_ref().map(|l| l.port)
    }

    pub fn fingerprint(&self) -> [u8; 32] {
        self.0.fingerprint
    }

    fn listen(&self) -> Result<u16, String> {
        let inner = &self.0;
        let mut listening = inner.listening.lock().unwrap();
        if let Some(l) = &*listening {
            return Ok(l.port);
        }
        // Só os testes usam loopback: uma porta livre não esbarra no app que estiver aberto.
        let ports = if inner.bind.is_loopback() { 0..1 } else { FIRST_PORT..FIRST_PORT + 6 };
        let socket = ports
            .chain([0])
            .find_map(|p| std::net::TcpListener::bind((inner.bind, p)).ok())
            .ok_or("Nenhuma porta de rede disponível")?;
        socket.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = socket.local_addr().map_err(|e| e.to_string())?.port();
        let _guard = inner.rt.enter();
        let socket = TcpListener::from_std(socket).map_err(|e| e.to_string())?;
        let task = inner.rt.spawn(accept_loop(inner.clone(), socket));
        let mdns = if inner.bind.is_loopback() { None } else { self.announce(port) };
        *listening = Some(Listening { port, task, mdns });
        Ok(port)
    }

    /// Permite ao aparelho reencontrar o PC quando o IP muda. Sem isso, ele ainda usa o último IP.
    fn announce(&self, port: u16) -> Option<ServiceDaemon> {
        let id = hex(&self.0.fingerprint[..10]);
        let daemon = ServiceDaemon::new().ok()?;
        let info = ServiceInfo::new(SERVICE, &id, &format!("{id}.local."), "", port, &[("fp", id.as_str())][..]).ok()?;
        daemon.register(info.enable_addr_auto()).ok()?;
        Some(daemon)
    }

    /// Abre um convite de uso único e devolve o texto do QR code.
    pub fn invite(&self, ttl: Duration) -> Result<String, String> {
        let port = self.listen()?;
        let ip = if self.0.bind.is_loopback() { self.0.bind } else { lan_ip().ok_or("Este PC não está em uma rede")? };
        let code: [u8; 5] = random();
        let until = Instant::now() + ttl;
        *self.0.pairing.lock().unwrap() = Some(Pairing { code: hex(&code), until, tries: 0 });

        let mut bytes = ip.octets().to_vec();
        bytes.extend(port.to_be_bytes());
        bytes.extend(&self.0.fingerprint[..10]);
        bytes.extend(code);

        let server = self.clone();
        self.0.rt.spawn(async move {
            sleep_until(until).await;
            let ours = server.0.pairing.lock().unwrap().as_ref().is_some_and(|p| p.until == until);
            if ours {
                server.cancel_invite();
            }
        });
        Ok(format!("DECK1{}", base32(&bytes)))
    }

    pub fn cancel_invite(&self) {
        let had = self.0.pairing.lock().unwrap().take().is_some();
        self.0.close_if_unused();
        if had {
            self.0.host.changed();
        }
    }

    pub fn inviting(&self) -> bool {
        self.0.pairing.lock().unwrap().is_some()
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let conns = self.0.conns.lock().unwrap();
        let online = |id: &str| conns.values().any(|c| c.device == id);
        self.0.devices.all().into_iter().map(|d| DeviceInfo { online: online(&d.id), id: d.id, name: d.name }).collect()
    }

    /// Apaga o aparelho e derruba a conexão dele na hora.
    pub fn revoke(&self, id: &str) -> Result<(), String> {
        self.0.devices.remove(id)?;
        self.0.conns.lock().unwrap().retain(|_, c| c.device != id);
        self.0.host.changed();
        // Dá tempo de avisar o aparelho antes de fechar a porta.
        let server = self.clone();
        self.0.rt.spawn(async move {
            sleep(Duration::from_secs(1)).await;
            server.0.close_if_unused();
        });
        Ok(())
    }

    pub fn config_changed(&self) {
        if !self.0.conns.lock().unwrap().is_empty() {
            self.0.send(None, &self.0.config_message());
        }
    }

    /// Envia para todos ou, com `device`, só para um aparelho.
    pub fn send(&self, device: Option<&str>, kind: &str, mut body: Value) {
        body["t"] = kind.into();
        self.0.send(device, &body);
    }
}

impl Inner {
    fn config_message(&self) -> Value {
        let c = self.host.config();
        let active = c.profiles.iter().find(|p| p.id == c.active_profile);
        json!({ "t": "config", "profile": active.map(view::profile) })
    }

    /// Um aparelho que não acompanha é desconectado, e recebe o estado inteiro ao voltar.
    fn send(&self, device: Option<&str>, body: &Value) {
        let text = body.to_string();
        self.conns
            .lock()
            .unwrap()
            .retain(|_, c| device.is_some_and(|d| d != c.device) || c.tx.try_send(text.clone()).is_ok());
    }

    fn close_if_unused(&self) {
        if !self.devices.all().is_empty() || self.pairing.lock().unwrap().is_some() {
            return;
        }
        if let Some(l) = self.listening.lock().unwrap().take() {
            l.task.abort();
            if let Some(m) = l.mdns {
                let _ = m.shutdown();
            }
        }
    }

    /// Confere o código. Acertar ou errar demais encerra o convite.
    fn use_code(&self, code: &str) -> bool {
        let mut pairing = self.pairing.lock().unwrap();
        let Some(p) = pairing.as_mut() else { return false };
        let ok = p.until > Instant::now() && p.code == code;
        p.tries += 1;
        if ok || p.tries >= MAX_TRIES {
            *pairing = None;
        }
        ok
    }
}

async fn accept_loop(inner: Arc<Inner>, socket: TcpListener) {
    let slots = Arc::new(Semaphore::new(16));
    loop {
        let Ok(slot) = slots.clone().acquire_owned().await else { return };
        match socket.accept().await {
            Ok((tcp, _)) => {
                let inner = inner.clone();
                tokio::spawn(async move {
                    let _slot = slot;
                    serve(inner, tcp).await;
                });
            }
            Err(_) => sleep(Duration::from_millis(200)).await,
        }
    }
}

/// Uma conexão, do aperto de mão até cair. Erros de rede apenas a encerram.
async fn serve(inner: Arc<Inner>, tcp: TcpStream) -> Option<()> {
    tcp.set_nodelay(true).ok()?;
    let limits = WebSocketConfig::default().max_message_size(Some(64 * 1024)).max_frame_size(Some(64 * 1024));
    let mut ws = timeout(HELLO_LIMIT, async {
        let tls = inner.tls.accept(tcp).await.ok()?;
        accept_async_with_config(tls, Some(limits)).await.ok()
    })
    .await
    .ok()??;

    let hello = timeout(HELLO_LIMIT, ws.next()).await.ok()??.ok()?;
    let device = match serde_json::from_str(hello.to_text().ok()?).ok()? {
        FromDevice::Pair { code, name } if inner.use_code(&code) => {
            let (id, key) = inner.devices.add(&name).ok()?;
            ws.send(Message::text(json!({ "t": "paired", "id": id, "key": key }).to_string())).await.ok()?;
            Some(id)
        }
        FromDevice::Auth { id, key } if inner.devices.verify(&id, &key) => Some(id),
        _ => None,
    };
    let denied = || Message::text(json!({ "t": "denied" }).to_string());
    let Some(device) = device else {
        ws.send(denied()).await.ok()?;
        return ws.close(None).await.ok();
    };

    let (tx, mut rx) = mpsc::channel(256);
    let conn = inner.next.fetch_add(1, Ordering::Relaxed);
    inner.conns.lock().unwrap().insert(conn, Conn { device: device.clone(), tx: tx.clone() });
    // Se o aparelho foi removido depois da conferência da chave, a remoção não viu esta conexão.
    if !inner.devices.contains(&device) {
        inner.conns.lock().unwrap().remove(&conn);
        ws.send(denied()).await.ok()?;
        return ws.close(None).await.ok();
    }
    inner.host.changed();
    let _ = tx.try_send(inner.config_message().to_string());
    drop(tx); // A única cópia fica em `conns`: tirar de lá encerra esta conexão.

    let mut deadline = Instant::now() + SILENCE_LIMIT;
    loop {
        tokio::select! {
            out = rx.recv() => match out {
                Some(text) => if ws.send(Message::text(text)).await.is_err() { break },
                None => {
                    if !inner.devices.contains(&device) {
                        let _ = ws.send(denied()).await;
                    }
                    let _ = ws.close(None).await;
                    break;
                }
            },
            message = ws.next() => {
                let Some(Ok(message)) = message else { break };
                deadline = Instant::now() + SILENCE_LIMIT;
                if let Message::Text(text) = message {
                    if let Some(reply) = handle(&inner, &device, &text) {
                        if ws.send(Message::text(reply.to_string())).await.is_err() { break }
                    }
                }
            }
            _ = sleep_until(deadline) => break,
        }
    }
    let gone = {
        let mut conns = inner.conns.lock().unwrap();
        conns.remove(&conn);
        // O aparelho pode já ter voltado por outra conexão.
        !conns.values().any(|c| c.device == device)
    };
    if gone {
        inner.host.watch(&device, None);
    }
    inner.host.changed();
    Some(())
}

fn handle(inner: &Inner, device: &str, text: &str) -> Option<Value> {
    let failed = |id: &str, error: String| Some(json!({ "t": "action", "state": "failed", "item": id, "error": error }));
    if !inner.devices.contains(device) {
        return None;
    }
    match serde_json::from_str(text).ok()? {
        FromDevice::Press { id, hold } => inner.host.press(device, &id, hold).err().and_then(|e| failed(&id, e)),
        FromDevice::Level { id, value } => inner.host.set_level(&id, value).err().and_then(|e| failed(&id, e)),
        FromDevice::Image { hash } => {
            let data = inner.host.image(&hash)?;
            Some(json!({ "t": "image", "hash": hash, "data": BASE64_STANDARD.encode(data) }))
        }
        FromDevice::Page { id } => {
            inner.host.watch(device, Some(&id));
            None
        }
        FromDevice::Pair { .. } | FromDevice::Auth { .. } => None,
    }
}

/// IP usado para sair para a rede. `connect` em UDP só escolhe a rota, sem enviar nada.
fn lan_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

fn base32(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut out, mut acc, mut bits) = (String::new(), 0u32, 0);
    for &b in bytes {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[(acc >> bits) as usize & 31] as char);
        }
        acc &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(ALPHABET[(acc << (5 - bits)) as usize & 31] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base32_segue_a_rfc_4648() {
        assert_eq!(super::base32(b"foobar"), "MZXW6YTBOI");
        assert_eq!(super::base32(&[0xff; 5]), "77777777");
    }
}
