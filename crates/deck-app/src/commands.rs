//! Comandos que a interface pode chamar.
//! São `async` para rodar fora da thread principal: criar janela em comando síncrono trava no Windows.

use crate::live::{self, Live};
use crate::windows;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use deck_core::{store::write_atomic, Config, Engine, Executor, Kind, Level, Media, ObsOp, ObsSettings, Profile, Show};
use deck_core::{Step, Store, VolumeOp, VERSION};
use deck_obs::{Obs, Settings};
use deck_server::Server;
use deck_windows::{Audio, Brightness, Target, Windows};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

const MAX_IMAGE: usize = 512 * 1024;
const MAX_IMPORT: u64 = 32 * 1024 * 1024;
const FORMAT: &str = "stream-deck-virtual";

/// Senha do OBS no Gerenciador de Credenciais do Windows.
const OBS_SECRET: &str = "StreamDeckVirtual/obs";

/// Quem executa as ações das teclas.
pub struct Exec {
    pub windows: Windows,
    pub obs: Obs,
}

impl Exec {
    pub fn set_level(&self, target: &Level, value: f32) -> Result<(), String> {
        let audio = &self.windows.audio;
        match target {
            Level::MasterVolume => audio.set(Target::Master, value),
            Level::Mic => audio.set(Target::Mic, value),
            Level::App(name) => audio.set(Target::App(name.clone()), value),
            Level::Brightness => self.windows.brightness.set(value),
            Level::Obs(name) => self.obs.set_volume(name, value),
        }
    }

    fn level(&self, target: &Level) -> Result<f32, String> {
        let audio = |t| self.windows.audio.get(t).map(|l| l.value);
        match target {
            Level::MasterVolume => audio(Target::Master),
            Level::Mic => audio(Target::Mic),
            Level::App(name) => audio(Target::App(name.clone())),
            Level::Brightness => self.windows.brightness.current(),
            Level::Obs(name) => {
                self.obs.state().inputs.get(name).map(|i| i.volume).ok_or_else(|| format!("O OBS não tem a fonte \"{name}\""))
            }
        }
    }
}

impl Executor for Exec {
    fn run(&self, step: &Step) -> Result<(), String> {
        match step {
            Step::Obs { op, name } => self.obs.call(*op, name),
            Step::Level { target, value, relative } => {
                let base = if *relative { self.level(target)? } else { 0.0 };
                self.set_level(target, (base + *value as f32 / 100.0).clamp(0.0, 1.0))
            }
            step => self.windows.run(step),
        }
    }
}

/// O que apertar um knob faz: mudo, ou alternar entre pouco brilho e o máximo.
fn knob_press(target: &Level, brightness: Option<f32>) -> Step {
    let op = VolumeOp::ToggleMute;
    match target {
        Level::MasterVolume => Step::Volume { op, app: None },
        Level::App(name) => Step::Volume { op, app: Some(name.clone()) },
        Level::Mic => Step::Mic { op },
        Level::Obs(name) => Step::Obs { op: ObsOp::Mute, name: name.clone() },
        Level::Brightness => {
            let value = if brightness.is_some_and(|b| b > 0.6) { 30 } else { 100 };
            Step::Level { target: Level::Brightness, value, relative: false }
        }
    }
}

pub struct InnerState {
    pub engine: Engine,
    pub exec: Arc<Exec>,
    pub live: Live,
    pub store: Store,
    pub config: Config,
}

pub struct App {
    engine: Engine,
    exec: Arc<Exec>,
    pub live: Live,
    images: PathBuf,
    store: Store,
    config: Mutex<Config>,
    notice: Mutex<Option<String>>,
    pending: Mutex<Option<Bundle>>,
    pub server: OnceLock<Server>,
}

impl App {
    pub fn new(s: InnerState) -> Self {
        App {
            engine: s.engine,
            exec: s.exec,
            live: s.live,
            images: s.store.dir().join("images"),
            store: s.store,
            config: Mutex::new(s.config),
            notice: Mutex::default(),
            pending: Mutex::default(),
            server: OnceLock::new(),
        }
    }

    pub fn set_notice(&self, notice: Option<String>) {
        *self.notice.lock().unwrap() = notice;
    }

    pub fn config(&self) -> MutexGuard<'_, Config> {
        self.config.lock().unwrap()
    }

    pub fn audio(&self) -> &Audio {
        &self.exec.windows.audio
    }

    pub fn brightness(&self) -> &Brightness {
        &self.exec.windows.brightness
    }

    pub fn obs(&self) -> &Obs {
        &self.exec.obs
    }

    /// Conecta ou desliga o OBS conforme a configuração.
    pub fn apply_obs(&self) {
        let obs = self.config().obs;
        let password = || deck_windows::load_secret(OBS_SECRET).unwrap_or_default();
        self.exec.obs.configure(obs.enabled.then(|| Settings { port: obs.port, password: password() }));
    }

    fn update(&self, change: impl FnOnce(&mut Config)) -> Result<Config, String> {
        self.change(change, true)
    }

    /// Ao salvar, só troca a configuração em memória se a gravação deu certo.
    fn change(&self, change: impl FnOnce(&mut Config), save: bool) -> Result<Config, String> {
        let mut current = self.config();
        let mut next = current.clone();
        change(&mut next);
        if save {
            self.store.save(&next)?;
        }
        let visible = next.active_profile != current.active_profile || next.profiles != current.profiles;
        *current = next.clone();
        drop(current); // O servidor lê a configuração, então a trava precisa estar livre.
        if let (true, Some(server)) = (visible, self.server.get()) {
            server.config_changed();
        }
        self.live.poke();
        Ok(next)
    }

    pub fn snapshot(&self) -> Config {
        self.config().clone()
    }

    pub fn image(&self, hash: &str) -> Option<Vec<u8>> {
        self.read_image(hash).ok()
    }

    pub fn press(&self, surface: &str, id: &str, hold: bool) -> Result<(), String> {
        self.live.touch();
        let kind = self.config().item(id).map(|i| i.kind.clone());
        let steps = match &kind {
            Some(Kind::Button { hold: steps, .. }) if hold => steps.clone(),
            Some(Kind::Button { tap, alt, .. }) if !alt.is_empty() => if self.live.flip(id) { tap.clone() } else { alt.clone() },
            Some(Kind::Button { tap, .. }) => tap.clone(),
            Some(Kind::Knob { target }) => vec![knob_press(target, self.brightness().get())],
            Some(Kind::Widget { show: Show::Timer, minutes }) => {
                self.live.press_timer(id, *minutes, hold);
                return Ok(());
            }
            Some(Kind::Widget { show: Show::Stopwatch, .. }) => {
                self.live.press_stopwatch(id, hold);
                return Ok(());
            }
            Some(Kind::Widget { show: Show::Counter, .. }) => return self.live.count(id, hold),
            Some(Kind::Widget { show: Show::NowPlaying, .. }) => vec![Step::Media { command: Media::PlayPause }],
            Some(_) => return Ok(()),
            None => return Err("Esta tecla não existe mais".into()),
        };
        self.engine.press(surface, id, steps);
        Ok(())
    }

    pub fn set_level(&self, id: &str, value: f32) -> Result<(), String> {
        self.live.touch();
        let target = match self.config().item(id).map(|i| &i.kind) {
            Some(Kind::Slider { target } | Kind::Knob { target }) => target.clone(),
            _ => return Err("Este controle não existe mais".into()),
        };
        if !value.is_finite() {
            return Err("Valor inválido".into());
        }
        self.exec.set_level(&target, value)
    }

    pub fn deck_pos(&self) -> Option<(i32, i32)> {
        self.config().deck_pos
    }

    pub fn save_deck_pos(&self, pos: (i32, i32)) {
        windows::report(self.update(|c| c.deck_pos = Some(pos)));
    }

    fn read_image(&self, hash: &str) -> Result<Vec<u8>, String> {
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Imagem inválida".into());
        }
        if let Some(cover) = self.live.cover(hash) {
            return Ok(cover);
        }
        std::fs::read(self.images.join(hash)).map_err(|e| format!("Imagem não encontrada: {e}"))
    }

    fn write_image(&self, bytes: &[u8]) -> Result<String, String> {
        image_type(bytes).ok_or("Use uma imagem PNG, JPG ou WebP de até 512 KB")?;
        let hash = live::hash(bytes);
        let path = self.images.join(&hash);
        if !path.exists() {
            let fail = |e: std::io::Error| format!("Não foi possível salvar a imagem: {e}");
            std::fs::create_dir_all(&self.images).map_err(fail)?;
            write_atomic(&path, bytes).map_err(fail)?;
        }
        Ok(hash)
    }
}

pub fn image_type(b: &[u8]) -> Option<&'static str> {
    if b.len() > MAX_IMAGE {
        None
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if b.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else {
        None
    }
}

/// Só uma escolha do usuário é gravada. A troca automática não gasta o disco.
pub fn activate_profile(app: &AppHandle, id: &str, by_user: bool) -> Result<(), String> {
    let state = app.state::<App>();
    let config = state.change(|c| c.active_profile = id.to_string(), by_user)?;
    if by_user {
        state.live.chosen_by_user();
    }
    app.emit("config", config).map_err(|e| e.to_string())
}

pub fn toggle_lock(app: &AppHandle) -> Result<(), String> {
    let config = app.state::<App>().update(|c| c.profile_locked = !c.profile_locked)?;
    app.emit("config", config).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct AppState {
    config: Config,
    notice: Option<String>,
}

#[tauri::command]
pub async fn get_state(app: State<'_, App>) -> Result<AppState, String> {
    let config = app.config().clone();
    let notice = app.notice.lock().unwrap().clone();
    Ok(AppState { config, notice })
}

#[tauri::command]
pub async fn save_config(window: WebviewWindow, app: State<'_, App>, config: Config) -> Result<(), String> {
    config.validate()?;
    let old = app.config().hotkey.clone();
    let changed = old != config.hotkey;
    if changed {
        windows::register_hotkey(window.app_handle(), Some(&old), &config.hotkey)?;
    }
    let new_hotkey = config.hotkey.clone();
    if config.active_profile != app.config().active_profile {
        app.live.chosen_by_user();
    }
    let saved = app.update(|c| *c = Config { deck_pos: c.deck_pos, obs: c.obs, ..config });
    let saved = match saved {
        Ok(c) => c,
        Err(e) => {
            if changed {
                windows::report(windows::register_hotkey(window.app_handle(), Some(&new_hotkey), &old));
            }
            return Err(e);
        }
    };
    live::watch_focus(window.app_handle());
    let from = window.label().to_string();
    window
        .emit_filter("config", saved, |t| !matches!(t, tauri::EventTarget::WebviewWindow { label } if *label == from))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn press(window: WebviewWindow, app: State<'_, App>, id: String, hold: bool) -> Result<(), String> {
    app.press(window.label(), &id, hold)
}

#[tauri::command]
pub async fn set_level(app: State<'_, App>, id: String, value: f32) -> Result<(), String> {
    app.set_level(&id, value)
}

/// A janela informa a página visível, para receber o estado das teclas dela.
#[tauri::command]
pub async fn watch(window: WebviewWindow, app: State<'_, App>, page: Option<String>) -> Result<(), String> {
    app.live.watch(window.label(), page.as_deref());
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsInfo {
    enabled: bool,
    port: u16,
    has_password: bool,
    connected: bool,
    problem: Option<String>,
    scenes: Vec<String>,
    inputs: Vec<String>,
    sources: Vec<String>,
}

#[tauri::command]
pub async fn obs_info(app: State<'_, App>) -> Result<ObsInfo, String> {
    let ObsSettings { enabled, port } = app.config().obs;
    let s = app.obs().state();
    Ok(ObsInfo {
        enabled,
        port,
        has_password: deck_windows::load_secret(OBS_SECRET).is_some(),
        connected: s.connected,
        problem: s.problem,
        scenes: s.scenes,
        inputs: s.inputs.into_keys().collect(),
        sources: s.sources.into_keys().collect(),
    })
}

/// Sem `password`, mantém a senha que já estava guardada.
#[tauri::command]
pub async fn set_obs(app: State<'_, App>, enabled: bool, port: u16, password: Option<String>) -> Result<(), String> {
    if port == 0 {
        return Err("Porta inválida".into());
    }
    if let Some(p) = password {
        deck_windows::save_secret(OBS_SECRET, &p)?;
    }
    app.update(|c| c.obs = ObsSettings { enabled, port })?;
    app.apply_obs();
    Ok(())
}

#[derive(Serialize)]
pub struct Programs {
    windows: Vec<String>,
    sounds: Vec<String>,
}

/// Programas abertos agora, para escolher no editor.
#[tauri::command]
pub async fn programs(app: State<'_, App>) -> Result<Programs, String> {
    let sounds = app.audio().apps().unwrap_or_default().into_keys().collect();
    Ok(Programs { windows: deck_windows::window_apps(), sounds })
}

/// Apps do menu Iniciar.
#[tauri::command]
pub async fn installed_apps() -> Result<Vec<deck_windows::InstalledApp>, String> {
    deck_windows::installed_apps()
}

/// Entradas e saídas de áudio ligadas.
#[tauri::command]
pub async fn sound_devices(app: State<'_, App>) -> Result<Vec<deck_windows::Device>, String> {
    app.audio().devices()
}

/// Ícone de um programa em RGBA. A interface converte e guarda como as outras imagens.
#[tauri::command]
pub async fn app_icon(target: String) -> Result<(u32, String), String> {
    let icon = deck_windows::app_icon(&target)?;
    Ok((icon.size, BASE64_STANDARD.encode(icon.rgba)))
}

#[tauri::command]
pub async fn pick_target(window: WebviewWindow, sound: bool) -> Option<String> {
    let dialog = window.dialog().file().set_parent(&window);
    let dialog = if sound {
        dialog.set_title("Escolha um som").add_filter("Sons", &["mp3", "wav", "ogg", "m4a", "flac", "wma", "aac"])
    } else {
        dialog.set_title("Escolha um programa ou arquivo")
    };
    dialog
        .blocking_pick_file()
        .map(|f| f.to_string())
}

#[tauri::command]
pub async fn store_image(app: State<'_, App>, data: String) -> Result<String, String> {
    let bytes = BASE64_STANDARD.decode(data).map_err(|e| e.to_string())?;
    app.write_image(&bytes)
}

#[tauri::command]
pub async fn get_image(app: State<'_, App>, hash: String) -> Result<String, String> {
    let bytes = app.read_image(&hash)?;
    let mime = image_type(&bytes).ok_or("Imagem inválida")?;
    Ok(format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes)))
}

#[derive(Serialize, Deserialize)]
struct Bundle {
    format: String,
    version: u32,
    profile: Profile,
    #[serde(default)]
    images: BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct Preview {
    name: String,
    risks: Vec<String>,
}

/// Devolve `false` se o usuário fechou a janela sem escolher.
#[tauri::command]
pub async fn export_profile(window: WebviewWindow, app: State<'_, App>, id: String) -> Result<bool, String> {
    let profile = app.config().profiles.iter().find(|p| p.id == id).cloned().ok_or("Este perfil não existe mais")?;
    let safe: String = profile.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '-' }).collect();
    let Some(path) = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("Perfil do deck", &["deck"])
        .set_file_name(format!("{safe}.deck"))
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let images = profile
        .images()
        .into_iter()
        .filter_map(|h| Some((h.to_string(), BASE64_STANDARD.encode(app.read_image(h).ok()?))))
        .collect();
    let bundle = Bundle { format: FORMAT.into(), version: VERSION, profile, images };
    let bytes = serde_json::to_vec(&bundle).map_err(|e| e.to_string())?;
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| format!("Não foi possível exportar: {e}"))?;
    Ok(true)
}

/// Lê e valida o arquivo, mas não muda nada até `confirm_import`.
#[tauri::command]
pub async fn preview_import(window: WebviewWindow, app: State<'_, App>) -> Result<Option<Preview>, String> {
    let Some(path) =
        window.dialog().file().set_parent(&window).add_filter("Perfil do deck", &["deck"]).blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_IMPORT {
        return Err("O arquivo é grande demais para ser um perfil".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let mut bundle: Bundle = serde_json::from_slice(&bytes).map_err(|_| "Este arquivo não é um perfil do deck")?;
    if bundle.format != FORMAT {
        return Err("Este arquivo não é um perfil do deck".into());
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    bundle.profile = bundle.profile.with_new_ids(&format!("imp{stamp}"));
    let mut checked = Config {
        version: bundle.version,
        active_profile: bundle.profile.id.clone(),
        profiles: vec![bundle.profile],
        ..Config::default()
    }
    .upgrade();
    checked.validate()?;
    bundle.profile = checked.profiles.remove(0);
    let preview = Preview { name: bundle.profile.name.clone(), risks: bundle.profile.risks() };
    *app.pending.lock().unwrap() = Some(bundle);
    Ok(Some(preview))
}

#[tauri::command]
pub async fn confirm_import(app: State<'_, App>, handle: AppHandle) -> Result<Config, String> {
    let bundle = app.pending.lock().unwrap().take().ok_or("Escolha o arquivo de novo")?;
    for (hash, data) in &bundle.images {
        let bytes = BASE64_STANDARD.decode(data).map_err(|_| "Uma imagem do perfil está corrompida")?;
        if app.write_image(&bytes)? != *hash {
            return Err("Uma imagem do perfil está corrompida".into());
        }
    }
    let config = app.update(|c| {
        c.active_profile = bundle.profile.id.clone();
        c.profiles.push(bundle.profile);
    })?;
    handle.emit_to(windows::DECK, "config", config.clone()).map_err(|e| e.to_string())?;
    Ok(config)
}

#[tauri::command]
pub async fn fit_deck(window: WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    windows::fit_deck(&window, width, height).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn show_deck(app: AppHandle) -> Result<(), String> {
    windows::show_deck(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn hide_deck(app: AppHandle) -> Result<(), String> {
    windows::hide_deck(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_editor(app: AppHandle) -> Result<(), String> {
    windows::open_editor(&app).map_err(|e| e.to_string())
}
