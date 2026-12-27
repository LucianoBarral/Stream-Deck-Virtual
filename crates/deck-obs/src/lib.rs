//! Cliente do obs-websocket v5, sempre com o OBS deste PC.
//! Mantém uma cópia do estado e reconecta sozinho quando o OBS abre.

use base64::prelude::{Engine, BASE64_STANDARD};
use deck_core::ObsOp;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::net::Ipv4Addr;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::time::{sleep_until, timeout, Instant};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{client_async, WebSocketStream};

const RETRY: Duration = Duration::from_secs(5);
const CONNECT_LIMIT: Duration = Duration::from_secs(3);
const REPLY_LIMIT: Duration = Duration::from_secs(5);
/// Geral, configuração, cenas, fontes, saídas, itens da cena e modo estúdio. Os medidores de volume ficam de fora: são dezenas por segundo.
const EVENTS: u32 = 1 | 1 << 1 | 1 << 2 | 1 << 3 | 1 << 6 | 1 << 7 | 1 << 10;
const WRONG_PASSWORD: u16 = 4009;

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub port: u16,
    pub password: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObsState {
    pub connected: bool,
    pub problem: Option<String>,
    pub scene: String,
    pub recording: bool,
    pub streaming: bool,
    pub scenes: Vec<String>,
    /// Fontes com áudio.
    pub inputs: BTreeMap<String, Input>,
    /// Itens da cena no ar: identificador e se aparece.
    pub sources: BTreeMap<String, (i64, bool)>,
    pub paused: bool,
    pub virtual_cam: bool,
    pub replay: bool,
    pub studio: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub muted: bool,
    /// Posição do controle, de 0 a 1, na mesma escala cúbica do OBS.
    pub volume: f32,
}

type Reply = Sender<Result<(), String>>;

enum Cmd {
    Configure(Option<Settings>),
    Call(ObsOp, String, Reply),
    Volume(String, f32),
}

#[derive(Clone)]
struct Shared {
    state: Arc<Mutex<ObsState>>,
    on_change: Arc<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn change(&self, f: impl FnOnce(&mut ObsState)) {
        let mut state = self.state.lock().unwrap();
        let before = state.clone();
        f(&mut state);
        let changed = *state != before;
        drop(state);
        if changed {
            (self.on_change)();
        }
    }
}

pub struct Obs {
    tx: UnboundedSender<Cmd>,
    shared: Shared,
}

impl Obs {
    /// Não conecta a nada até `configure`.
    pub fn start(rt: &Handle, on_change: impl Fn() + Send + Sync + 'static) -> Self {
        let (tx, rx) = unbounded_channel();
        let shared = Shared { state: Arc::default(), on_change: Arc::new(on_change) };
        rt.spawn(run(rx, shared.clone()));
        Obs { tx, shared }
    }

    /// `None` desliga a integração.
    pub fn configure(&self, settings: Option<Settings>) {
        let _ = self.tx.send(Cmd::Configure(settings));
    }

    pub fn state(&self) -> ObsState {
        self.shared.state.lock().unwrap().clone()
    }

    /// Espera a resposta do OBS. Não chamar da thread do tokio.
    pub fn call(&self, op: ObsOp, name: &str) -> Result<(), String> {
        self.ask(|tx| Cmd::Call(op, name.to_string(), tx))
    }

    /// Não espera a resposta: é chamada a cada passo de um controle girando.
    pub fn set_volume(&self, name: &str, value: f32) -> Result<(), String> {
        if !self.shared.state.lock().unwrap().connected {
            return Err(closed());
        }
        self.tx.send(Cmd::Volume(name.to_string(), value.clamp(0.0, 1.0))).map_err(|_| "A conexão com o OBS parou".into())
    }

    fn ask(&self, cmd: impl FnOnce(Reply) -> Cmd) -> Result<(), String> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.tx.send(cmd(tx)).map_err(|_| "A conexão com o OBS parou")?;
        rx.recv_timeout(REPLY_LIMIT).map_err(|_| "O OBS não respondeu".to_string())?
    }
}

enum End {
    Quit,
    Configure(Option<Settings>),
    /// O OBS fechou ou nem abriu: tenta de novo daqui a pouco.
    Lost(String),
    /// Insistir com a senha errada não adianta: espera uma nova configuração.
    Denied(String),
}

async fn run(mut rx: UnboundedReceiver<Cmd>, shared: Shared) {
    let mut settings: Option<Settings> = None;
    loop {
        let (problem, wake) = match &settings {
            None => (None, None),
            Some(s) => match session(s, &mut rx, &shared).await {
                End::Quit => return,
                End::Configure(next) => {
                    settings = next;
                    shared.change(|s| *s = ObsState::default());
                    continue;
                }
                End::Lost(e) => (Some(e), Some(Instant::now() + RETRY)),
                End::Denied(e) => (Some(e), None),
            },
        };
        shared.change(|s| *s = ObsState { problem: problem.clone(), ..ObsState::default() });
        loop {
            let pause = async {
                match wake {
                    Some(at) => sleep_until(at).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                _ = pause => break,
                cmd = rx.recv() => match cmd {
                    None => return,
                    Some(Cmd::Configure(next)) => { settings = next; break }
                    Some(Cmd::Volume(..)) => {}
                    Some(Cmd::Call(_, _, reply)) => {
                        let e = problem.clone().unwrap_or_else(|| "Conecte o OBS pelo editor".into());
                        let _ = reply.send(Err(e));
                    }
                },
            }
        }
    }
}

type Ws = WebSocketStream<TcpStream>;

/// O que fazer com a resposta de cada pedido.
enum Wait {
    Reply(Reply),
    Nothing,
    Scenes,
    Recording,
    Streaming,
    Inputs,
    Mute(String),
    Volume(String),
    /// Itens da cena com este nome.
    Sources(String),
    VirtualCam,
    Replay,
    Studio,
}

struct Session {
    ws: Ws,
    next: u64,
    waiting: HashMap<String, Wait>,
}

impl Session {
    async fn request(&mut self, kind: &str, data: Value, wait: Wait) -> Result<(), String> {
        self.next += 1;
        let id = self.next.to_string();
        self.waiting.insert(id.clone(), wait);
        let body = json!({ "op": 6, "d": { "requestType": kind, "requestId": id, "requestData": data } });
        self.ws.send(Message::text(body.to_string())).await.map_err(|_| closed())
    }

    async fn load(&mut self) -> Result<(), String> {
        self.request("GetSceneList", json!({}), Wait::Scenes).await?;
        self.request("GetRecordStatus", json!({}), Wait::Recording).await?;
        self.request("GetStreamStatus", json!({}), Wait::Streaming).await?;
        self.request("GetVirtualCamStatus", json!({}), Wait::VirtualCam).await?;
        self.request("GetReplayBufferStatus", json!({}), Wait::Replay).await?;
        self.request("GetStudioModeEnabled", json!({}), Wait::Studio).await?;
        self.request("GetInputList", json!({}), Wait::Inputs).await
    }

    async fn load_input(&mut self, name: &str) -> Result<(), String> {
        self.request("GetInputMute", json!({ "inputName": name }), Wait::Mute(name.into())).await?;
        self.request("GetInputVolume", json!({ "inputName": name }), Wait::Volume(name.into())).await
    }

    async fn load_sources(&mut self, scene: &str) -> Result<(), String> {
        self.request("GetSceneItemList", json!({ "sceneName": scene }), Wait::Sources(scene.into())).await
    }
}

fn closed() -> String {
    "O OBS está fechado ou com o servidor WebSocket desligado".into()
}

pub fn authentication(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |parts: [&str; 2]| BASE64_STANDARD.encode(Sha256::digest(parts.concat()));
    hash([&hash([password, salt]), challenge])
}

/// Lê a próxima mensagem JSON. O erro já diz como a conexão acabou.
async fn read(ws: &mut Ws) -> Result<Value, End> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(t))) => {
                if let Ok(v) = serde_json::from_str(&t) {
                    return Ok(v);
                }
            }
            Some(Ok(Message::Close(Some(f)))) if f.code == CloseCode::from(WRONG_PASSWORD) => {
                return Err(End::Denied("A senha do OBS está errada. Corrija no editor.".into()));
            }
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Err(End::Lost(closed())),
            Some(Ok(_)) => {}
        }
    }
}

async fn open(s: &Settings) -> Result<Ws, End> {
    let lost = || End::Lost(closed());
    let tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, s.port)).await.map_err(|_| lost())?;
    let _ = tcp.set_nodelay(true);
    let (mut ws, _) = client_async(format!("ws://127.0.0.1:{}/", s.port), tcp).await.map_err(|_| lost())?;
    let hello = read(&mut ws).await?;
    let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": EVENTS });
    if let (Some(salt), Some(challenge)) =
        (hello["d"]["authentication"]["salt"].as_str(), hello["d"]["authentication"]["challenge"].as_str())
    {
        if s.password.is_empty() {
            return Err(End::Denied("O OBS pede uma senha. Informe no editor.".into()));
        }
        identify["authentication"] = authentication(&s.password, salt, challenge).into();
    }
    ws.send(Message::text(json!({ "op": 1, "d": identify }).to_string())).await.map_err(|_| lost())?;
    while read(&mut ws).await?["op"] != 2 {}
    Ok(ws)
}

async fn session(settings: &Settings, rx: &mut UnboundedReceiver<Cmd>, shared: &Shared) -> End {
    let ws = match timeout(CONNECT_LIMIT, open(settings)).await {
        Ok(Ok(ws)) => ws,
        Ok(Err(end)) => return end,
        Err(_) => return End::Lost(closed()),
    };
    let mut s = Session { ws, next: 0, waiting: HashMap::new() };
    if let Err(e) = s.load().await {
        return End::Lost(e);
    }
    shared.change(|st| *st = ObsState { connected: true, ..ObsState::default() });
    loop {
        let result = tokio::select! {
            cmd = rx.recv() => match cmd {
                None => return End::Quit,
                Some(Cmd::Configure(next)) => return End::Configure(next),
                Some(Cmd::Call(op, name, reply)) => {
                    let (scene, source, studio) = {
                        let st = shared.state.lock().unwrap();
                        (st.scene.clone(), st.sources.get(&name).copied(), st.studio)
                    };
                    let (kind, data) = match op {
                        ObsOp::Scene => ("SetCurrentProgramScene", json!({ "sceneName": name })),
                        ObsOp::Record => ("ToggleRecord", json!({})),
                        ObsOp::PauseRecord => ("ToggleRecordPause", json!({})),
                        ObsOp::Stream => ("ToggleStream", json!({})),
                        ObsOp::Mute => ("ToggleInputMute", json!({ "inputName": name })),
                        ObsOp::VirtualCam => ("ToggleVirtualCam", json!({})),
                        ObsOp::Replay => ("ToggleReplayBuffer", json!({})),
                        ObsOp::SaveReplay => ("SaveReplayBuffer", json!({})),
                        ObsOp::Studio => ("SetStudioModeEnabled", json!({ "studioModeEnabled": !studio })),
                        ObsOp::Transition => ("TriggerStudioModeTransition", json!({})),
                        ObsOp::Source => match source {
                            Some((id, on)) => {
                                ("SetSceneItemEnabled", json!({ "sceneName": scene, "sceneItemId": id, "sceneItemEnabled": !on }))
                            }
                            None => {
                                let _ = reply.send(Err(format!("A cena no ar não tem a fonte \"{name}\"")));
                                continue;
                            }
                        },
                    };
                    s.request(kind, data, Wait::Reply(reply)).await
                }
                Some(Cmd::Volume(name, v)) => {
                    let data = json!({ "inputName": name, "inputVolumeMul": v.powi(3) });
                    s.request("SetInputVolume", data, Wait::Nothing).await
                }
            },
            message = read(&mut s.ws) => match message {
                Err(end) => return end,
                Ok(m) if m["op"] == 5 => event(&mut s, &m["d"], shared).await,
                Ok(m) if m["op"] == 7 => response(&mut s, &m["d"], shared).await,
                Ok(_) => Ok(()),
            },
        };
        if let Err(e) = result {
            return End::Lost(e);
        }
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn fader(mul: &Value) -> f32 {
    (mul.as_f64().unwrap_or(0.0) as f32).cbrt().clamp(0.0, 1.0)
}

fn scene_names(v: &Value) -> Vec<String> {
    // O OBS lista de baixo para cima.
    v.as_array().into_iter().flatten().rev().map(|s| text(&s["sceneName"])).collect()
}

async fn event(s: &mut Session, d: &Value, shared: &Shared) -> Result<(), String> {
    let data = &d["eventData"];
    match d["eventType"].as_str().unwrap_or_default() {
        "CurrentProgramSceneChanged" => {
            let scene = text(&data["sceneName"]);
            shared.change(|st| {
                st.scene = scene.clone();
                st.sources.clear();
            });
            s.load_sources(&scene).await?;
        }
        "SceneItemCreated" | "SceneItemRemoved" => {
            let scene = shared.state.lock().unwrap().scene.clone();
            if data["sceneName"] == *scene {
                s.load_sources(&scene).await?;
            }
        }
        "SceneItemEnableStateChanged" => shared.change(|st| {
            if data["sceneName"] == *st.scene {
                let id = data["sceneItemId"].as_i64();
                for (_, on) in st.sources.values_mut().filter(|(i, _)| Some(*i) == id) {
                    *on = data["sceneItemEnabled"] == true;
                }
            }
        }),
        // Uma gravação pausada chega como inativa, mas ainda está em andamento.
        "RecordStateChanged" => shared.change(|st| {
            st.paused = data["outputState"] == "OBS_WEBSOCKET_OUTPUT_PAUSED";
            st.recording = st.paused || data["outputActive"] == true;
        }),
        "VirtualcamStateChanged" => shared.change(|st| st.virtual_cam = data["outputActive"] == true),
        "ReplayBufferStateChanged" => shared.change(|st| st.replay = data["outputActive"] == true),
        "StudioModeStateChanged" => shared.change(|st| st.studio = data["studioModeEnabled"] == true),
        "StreamStateChanged" => shared.change(|st| st.streaming = data["outputActive"] == true),
        "InputMuteStateChanged" => {
            shared.change(|st| st.inputs.entry(text(&data["inputName"])).or_default().muted = data["inputMuted"] == true);
        }
        "InputVolumeChanged" => {
            shared.change(|st| st.inputs.entry(text(&data["inputName"])).or_default().volume = fader(&data["inputVolumeMul"]));
        }
        "SceneListChanged" => shared.change(|st| st.scenes = scene_names(&data["scenes"])),
        "InputRemoved" => shared.change(|st| { st.inputs.remove(&text(&data["inputName"])); }),
        "InputCreated" => {
            let name = text(&data["inputName"]);
            s.load_input(&name).await?;
        }
        "InputNameChanged" | "SceneNameChanged" | "CurrentSceneCollectionChanged" => {
            shared.change(|st| st.inputs.clear());
            s.load().await?;
        }
        _ => {}
    }
    Ok(())
}

async fn response(s: &mut Session, d: &Value, shared: &Shared) -> Result<(), String> {
    let Some(wait) = s.waiting.remove(d["requestId"].as_str().unwrap_or_default()) else { return Ok(()) };
    let ok = d["requestStatus"]["result"] == true;
    let data = &d["responseData"];
    match wait {
        Wait::Reply(reply) => {
            let _ = reply.send(if ok { Ok(()) } else { Err(refusal(&d["requestStatus"])) });
        }
        Wait::Nothing => {}
        _ if !ok => {} // Uma fonte sem áudio recusa a pergunta sobre o mudo.
        Wait::Scenes => {
            let scene = text(&data["currentProgramSceneName"]);
            shared.change(|st| {
                st.scene = scene.clone();
                st.scenes = scene_names(&data["scenes"]);
            });
            s.load_sources(&scene).await?;
        }
        Wait::Sources(scene) => shared.change(|st| {
            if st.scene == scene {
                let item = |i: &Value| (text(&i["sourceName"]), (i["sceneItemId"].as_i64().unwrap_or(0), i["sceneItemEnabled"] == true));
                st.sources = data["sceneItems"].as_array().into_iter().flatten().map(item).collect();
            }
        }),
        Wait::Recording => shared.change(|st| {
            st.recording = data["outputActive"] == true;
            st.paused = data["outputPaused"] == true;
        }),
        Wait::VirtualCam => shared.change(|st| st.virtual_cam = data["outputActive"] == true),
        Wait::Replay => shared.change(|st| st.replay = data["outputActive"] == true),
        Wait::Studio => shared.change(|st| st.studio = data["studioModeEnabled"] == true),
        Wait::Streaming => shared.change(|st| st.streaming = data["outputActive"] == true),
        Wait::Inputs => {
            for input in data["inputs"].as_array().into_iter().flatten() {
                let name = text(&input["inputName"]);
                s.load_input(&name).await?;
            }
        }
        Wait::Mute(name) => shared.change(|st| st.inputs.entry(name).or_default().muted = data["inputMuted"] == true),
        Wait::Volume(name) => shared.change(|st| st.inputs.entry(name).or_default().volume = fader(&data["inputVolumeMul"])),
    }
    Ok(())
}

fn refusal(status: &Value) -> String {
    match status["code"].as_u64() {
        Some(600) => "Essa cena ou fonte não existe mais no OBS".into(),
        _ => format!("O OBS recusou: {}", status["comment"].as_str().unwrap_or("sem explicação")),
    }
}
