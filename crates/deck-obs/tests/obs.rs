//! Um OBS falso, que segue o protocolo v5, em 127.0.0.1.

use deck_core::ObsOp;
use deck_obs::{authentication, Input, Obs, ObsState, Settings};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Handle;
use tokio_tungstenite::tungstenite::protocol::{frame::coding::CloseCode, CloseFrame};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{accept_async, WebSocketStream};

const PASSWORD: &str = "segredo";

#[test]
fn autenticacao_segue_o_exemplo_da_documentacao_do_obs() {
    let got = authentication(
        "supersecretpassword",
        "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=",
        "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=",
    );
    assert_eq!(got, "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=");
}

async fn read(ws: &mut WebSocketStream<TcpStream>) -> Option<Value> {
    loop {
        match ws.next().await?.ok()? {
            Message::Text(t) => return serde_json::from_str(&t).ok(),
            Message::Close(_) => return None,
            _ => {}
        }
    }
}

/// Atende uma conexão até o cliente sair ou alguém transmitir (o que aqui derruba o OBS).
async fn fake_obs(listener: &TcpListener) -> Option<()> {
    let (tcp, _) = listener.accept().await.ok()?;
    let mut ws = accept_async(tcp).await.ok()?;
    let send = |v: Value| Message::text(v.to_string());
    ws.send(send(json!({ "op": 0, "d": { "rpcVersion": 1, "authentication": { "salt": "sal", "challenge": "desafio" } } }))).await.ok()?;
    let hello = read(&mut ws).await?;
    if hello["d"]["authentication"] != authentication(PASSWORD, "sal", "desafio") {
        let frame = CloseFrame { code: CloseCode::from(4009), reason: "".into() };
        return ws.close(Some(frame)).await.ok();
    }
    ws.send(send(json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } }))).await.ok()?;
    let (mut muted, mut cam) = (false, true);
    loop {
        let m = read(&mut ws).await?;
        let (kind, data) = (m["d"]["requestType"].as_str()?, &m["d"]["requestData"]);
        let mut status = json!({ "result": true, "code": 100 });
        let mut out = json!({});
        let mut event = None;
        match kind {
            "GetSceneList" => out = json!({ "currentProgramSceneName": "Jogo", "scenes": [{ "sceneName": "Pausa" }, { "sceneName": "Jogo" }] }),
            "GetRecordStatus" | "GetStreamStatus" | "GetVirtualCamStatus" => out = json!({ "outputActive": false }),
            "GetInputList" => out = json!({ "inputs": [{ "inputName": "Mic" }, { "inputName": "Imagem" }] }),
            "GetInputMute" if data["inputName"] == "Mic" => out = json!({ "inputMuted": muted }),
            "GetReplayBufferStatus" => status = json!({ "result": false, "code": 604 }),
            "GetStudioModeEnabled" => out = json!({ "studioModeEnabled": false }),
            "GetInputVolume" if data["inputName"] == "Mic" => out = json!({ "inputVolumeMul": 0.125 }),
            "GetInputVolume" => status = json!({ "result": false, "code": 604 }),
            "SetInputVolume" => {
                event = Some(json!({ "eventType": "InputVolumeChanged", "eventData": { "inputName": "Mic", "inputVolumeMul": data["inputVolumeMul"] } }));
            }
            "GetSceneItemList" => out = json!({ "sceneItems": [{ "sourceName": "Webcam", "sceneItemId": 7, "sceneItemEnabled": cam }] }),
            "SetSceneItemEnabled" if data["sceneItemId"] == 7 => {
                cam = data["sceneItemEnabled"] == true;
                event = Some(json!({ "eventType": "SceneItemEnableStateChanged", "eventData": { "sceneName": data["sceneName"], "sceneItemId": 7, "sceneItemEnabled": cam } }));
            }
            "ToggleRecordPause" => {
                event = Some(json!({ "eventType": "RecordStateChanged", "eventData": { "outputActive": false, "outputState": "OBS_WEBSOCKET_OUTPUT_PAUSED" } }));
            }
            "GetInputMute" => status = json!({ "result": false, "code": 604 }),
            "SetCurrentProgramScene" if data["sceneName"] == "Pausa" => {
                event = Some(json!({ "eventType": "CurrentProgramSceneChanged", "eventData": { "sceneName": "Pausa" } }));
            }
            "SetCurrentProgramScene" => status = json!({ "result": false, "code": 600 }),
            "ToggleRecord" => event = Some(json!({ "eventType": "RecordStateChanged", "eventData": { "outputActive": true } })),
            "ToggleInputMute" => {
                muted = !muted;
                event = Some(json!({ "eventType": "InputMuteStateChanged", "eventData": { "inputName": "Mic", "inputMuted": muted } }));
            }
            _ => return None,
        }
        ws.send(send(json!({ "op": 7, "d": { "requestId": m["d"]["requestId"], "requestStatus": status, "responseData": out } }))).await.ok()?;
        if let Some(e) = event {
            ws.send(send(json!({ "op": 5, "d": e }))).await.ok()?;
        }
    }
}

async fn setup(password: &str) -> Arc<Obs> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            fake_obs(&listener).await;
        }
    });
    let obs = Arc::new(Obs::start(&Handle::current(), || {}));
    obs.configure(Some(Settings { port, password: password.into() }));
    obs
}

async fn until(obs: &Obs, what: &str, ok: impl Fn(&ObsState) -> bool) -> ObsState {
    for _ in 0..700 {
        let s = obs.state();
        if ok(&s) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("não aconteceu: {what}. Estado: {:?}", obs.state());
}

async fn call(obs: &Arc<Obs>, op: ObsOp, name: &'static str) -> Result<(), String> {
    let obs = obs.clone();
    tokio::task::spawn_blocking(move || obs.call(op, name)).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn acompanha_o_estado_e_manda_comandos() {
    let obs = setup(PASSWORD).await;
    let s = until(&obs, "carregar", |s| s.connected && s.sources.contains_key("Webcam") && s.inputs.get("Mic").is_some_and(|i| i.volume > 0.0)).await;
    assert_eq!((s.scene.as_str(), s.recording), ("Jogo", false));
    assert_eq!(s.scenes, ["Jogo", "Pausa"]);
    assert_eq!(s.inputs.into_iter().collect::<Vec<_>>(), [("Mic".to_string(), Input { muted: false, volume: 0.5 })], "imagem não tem áudio");

    call(&obs, ObsOp::Scene, "Pausa").await.unwrap();
    call(&obs, ObsOp::Record, "").await.unwrap();
    call(&obs, ObsOp::Mute, "Mic").await.unwrap();
    until(&obs, "mudar", |s| s.scene == "Pausa" && s.recording && s.inputs["Mic"].muted && s.sources.contains_key("Webcam")).await;

    call(&obs, ObsOp::Source, "Webcam").await.unwrap();
    call(&obs, ObsOp::PauseRecord, "").await.unwrap();
    obs.set_volume("Mic", 0.8).unwrap();
    let hidden = |s: &ObsState| !s.sources["Webcam"].1 && s.paused && s.recording;
    until(&obs, "esconder, pausar e mudar o volume", |s| hidden(s) && (s.inputs["Mic"].volume - 0.8).abs() < 0.01).await;
    assert!(call(&obs, ObsOp::Source, "Outra").await.unwrap_err().contains("não tem a fonte"));
    assert!(call(&obs, ObsOp::Scene, "Sumiu").await.unwrap_err().contains("não existe mais"));
}

#[tokio::test(flavor = "multi_thread")]
async fn senha_errada_explica_e_para_de_insistir() {
    let obs = setup("outra").await;
    let s = until(&obs, "recusar", |s| s.problem.is_some()).await;
    assert!(!s.connected && s.problem.unwrap().contains("senha"));
    assert!(call(&obs, ObsOp::Record, "").await.unwrap_err().contains("senha"));
}

#[tokio::test(flavor = "multi_thread")]
async fn queda_apaga_o_estado_e_reconecta_sozinho() {
    let obs = setup(PASSWORD).await;
    until(&obs, "conectar", |s| s.connected).await;
    assert!(call(&obs, ObsOp::Stream, "").await.is_err());
    let s = until(&obs, "cair", |s| !s.connected).await;
    assert!(s.scene.is_empty() && s.inputs.is_empty());
    until(&obs, "voltar", |s| s.connected).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn desligado_nao_conecta_e_responde_na_hora() {
    let obs = Arc::new(Obs::start(&Handle::current(), || {}));
    assert!(call(&obs, ObsOp::Record, "").await.unwrap_err().contains("editor"));
}
