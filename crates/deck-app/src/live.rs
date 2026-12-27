//! Estado ao vivo das teclas visíveis.
//! Uma thread dorme até algo mudar, recalcula o que está na tela e envia só as diferenças.
//! CPU, música e volume por programa só são acompanhados enquanto uma página visível precisa deles.

use crate::commands::{self, App};
use crate::{remote, windows};
use deck_core::{store::write_atomic, Config, Item, Kind, Level, Media, ObsOp, Show, Step, VolumeOp};
use deck_obs::ObsState;
use deck_windows::{Cpu, Gpu, LevelState, Net, Player, Target};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const SAMPLE: Duration = Duration::from_secs(1);
/// Tempo sem toques até o deck contar como parado.
const CALM: Duration = Duration::from_secs(10 * 60);
const FOREVER: Duration = Duration::from_secs(24 * 60 * 60);

/// O que muda em uma tecla. A interface só desenha isto.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
struct Cell {
    /// De 0 a 1: volume, CPU ou memória.
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<f32>,
    /// Acesa: mudo ligado, gravando, cena no ar, timer terminado, tocando.
    #[serde(skip_serializing_if = "Option::is_none")]
    on: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sub: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    art: Option<String>,
    /// Milissegundos que faltam no timer. A contagem anda na tela de quem recebe.
    #[serde(skip_serializing_if = "Option::is_none")]
    left: Option<u64>,
    run: bool,
    /// Conta para cima: `left` é o tempo que já passou.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    up: bool,
    off: bool,
    /// Ícone deste momento, quando não é o que está na tecla.
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(skip)]
    ends: Option<Instant>,
}

impl Cell {
    /// Um timer andando não é novidade: só conta como mudança se o fim mudou.
    fn same(&self, other: &Cell) -> bool {
        let still = |c: &Cell| Cell { left: c.left.filter(|_| !c.run), ..c.clone() };
        still(self) == still(other)
    }
}

#[derive(Clone, Copy)]
enum Timer {
    Running(Instant),
    Paused(Duration),
    Done,
    /// Cronômetro andando desde este instante.
    Up(Instant),
    Stopped(Duration),
}

struct Watch {
    page: String,
    sent: HashMap<String, Cell>,
    fresh: bool,
}

struct Playing {
    title: String,
    artist: String,
    playing: bool,
    cover: Option<(String, Vec<u8>)>,
}

pub struct Live {
    wake: Sender<()>,
    watched: Mutex<HashMap<String, Watch>>,
    timers: Mutex<HashMap<String, Timer>>,
    playing: Mutex<Option<Playing>>,
    /// Teclas de dois estados que estão no segundo.
    flipped: Mutex<HashSet<String>>,
    /// Teclas que mudaram de estado e ainda estão executando.
    flipping: Mutex<HashSet<String>>,
    counters: Mutex<BTreeMap<String, u64>>,
    counters_file: PathBuf,
    /// Último toque em uma tecla, slider ou knob.
    touched: Mutex<Option<Instant>>,
    /// Perfil escolhido pelo usuário, para onde voltar quando a troca automática acaba.
    base: Mutex<Option<String>>,
}

impl Live {
    pub fn new(wake: Sender<()>, counters_file: PathBuf) -> Self {
        let counters = std::fs::read(&counters_file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Live {
            wake,
            watched: Mutex::default(),
            timers: Mutex::default(),
            playing: Mutex::default(),
            flipped: Mutex::default(),
            flipping: Mutex::default(),
            counters: Mutex::new(counters),
            counters_file,
            touched: Mutex::default(),
            base: Mutex::default(),
        }
    }

    pub fn touch(&self) {
        *self.touched.lock().unwrap() = Some(Instant::now());
    }

    /// Reiniciar agora não atrapalha: ninguém toca há um tempo, e nada que só existe na memória se perde.
    pub fn resting(&self) -> bool {
        self.touched.lock().unwrap().is_none_or(|t| t.elapsed() >= CALM)
            && self.flipped.lock().unwrap().is_empty()
            && self.timers.lock().unwrap().values().all(|t| matches!(t, Timer::Done))
    }

    pub fn poke(&self) {
        let _ = self.wake.send(());
    }

    /// Informa a página que uma superfície mostra. `None` quando ela some.
    pub fn watch(&self, surface: &str, page: Option<&str>) {
        let mut watched = self.watched.lock().unwrap();
        match page {
            Some(p) => {
                watched.insert(surface.into(), Watch { page: p.into(), sent: HashMap::new(), fresh: true });
            }
            None => drop(watched.remove(surface)),
        }
        drop(watched);
        self.poke();
    }

    /// Tocar inicia, pausa e continua. Depois de terminar, tocar ou segurar zera.
    pub fn press_timer(&self, id: &str, minutes: u16, reset: bool) {
        let mut timers = self.timers.lock().unwrap();
        let now = Instant::now();
        let next = match timers.remove(id) {
            _ if reset => None,
            None => Some(Timer::Running(now + Duration::from_secs(minutes as u64 * 60))),
            Some(Timer::Running(ends)) => Some(Timer::Paused(ends.saturating_duration_since(now))),
            Some(Timer::Paused(left)) => Some(Timer::Running(now + left)),
            Some(_) => None,
        };
        if let Some(t) = next {
            timers.insert(id.into(), t);
        }
        drop(timers);
        self.poke();
    }

    /// Tocar inicia, para e continua. Segurar zera.
    pub fn press_stopwatch(&self, id: &str, reset: bool) {
        let mut timers = self.timers.lock().unwrap();
        let now = Instant::now();
        let next = match timers.remove(id) {
            _ if reset => None,
            Some(Timer::Up(since)) => Some(Timer::Stopped(now - since)),
            Some(Timer::Stopped(d)) => Some(Timer::Up(now.checked_sub(d).unwrap_or(now))),
            _ => Some(Timer::Up(now)),
        };
        if let Some(t) = next {
            timers.insert(id.into(), t);
        }
        drop(timers);
        self.poke();
    }

    /// Soma um, ou zera. O valor sobrevive a reinícios.
    pub fn count(&self, id: &str, reset: bool) -> Result<(), String> {
        let mut counters = self.counters.lock().unwrap();
        if reset {
            counters.remove(id);
        } else {
            *counters.entry(id.into()).or_default() += 1;
        }
        let saved = serde_json::to_vec(&*counters).map_err(|e| e.to_string()).and_then(|b| {
            write_atomic(&self.counters_file, &b).map_err(|e| format!("Não foi possível guardar o contador: {e}"))
        });
        drop(counters);
        self.poke();
        saved
    }

    /// Alterna uma tecla de dois estados. Devolve `true` quando ela entra no segundo estado.
    pub fn flip(&self, id: &str) -> bool {
        self.flipping.lock().unwrap().insert(id.into());
        self.turn(id)
    }

    /// A tecla terminou. Se falhou, volta ao estado de antes do toque, para o ícone não mentir.
    pub fn settle(&self, id: &str, failed: bool) {
        if self.flipping.lock().unwrap().remove(id) && failed {
            self.turn(id);
        }
    }

    fn turn(&self, id: &str) -> bool {
        let mut flipped = self.flipped.lock().unwrap();
        let on = !flipped.remove(id);
        if on {
            flipped.insert(id.into());
        }
        drop(flipped);
        self.poke();
        on
    }

    pub fn cover(&self, hash: &str) -> Option<Vec<u8>> {
        let playing = self.playing.lock().unwrap();
        playing.as_ref()?.cover.as_ref().filter(|(h, _)| h == hash).map(|(_, bytes)| bytes.clone())
    }

    /// O usuário escolheu o perfil: a troca automática não tem mais para onde voltar.
    pub fn chosen_by_user(&self) {
        *self.base.lock().unwrap() = None;
    }
}

#[derive(Default)]
struct Needs {
    any: bool,
    apps: bool,
    metrics: bool,
    gpu: bool,
    net: bool,
    playing: bool,
    brightness: bool,
    devices: bool,
}

fn visible<'a>(c: &'a Config, page: &'a str) -> impl Iterator<Item = &'a Item> {
    let profile = c.profiles.iter().find(|p| p.id == c.active_profile);
    let on_page = profile.into_iter().flat_map(|p| &p.pages).filter(move |g| g.id == page).flat_map(|g| &g.items);
    on_page.chain(profile.into_iter().flat_map(|p| p.shown_dials())) // A faixa aparece em todas as páginas.
}

fn needs(c: &Config, watched: &HashMap<String, Watch>) -> Needs {
    let mut n = Needs { any: !watched.is_empty(), ..Needs::default() };
    for item in watched.values().flat_map(|w| visible(c, &w.page)) {
        match &item.kind {
            Kind::Slider { target: Level::App(_) } | Kind::Knob { target: Level::App(_) } => n.apps = true,
            Kind::Slider { target: Level::Brightness } | Kind::Knob { target: Level::Brightness } => n.brightness = true,
            Kind::Widget { show: Show::Cpu | Show::Ram | Show::Disk | Show::Battery, .. } => n.metrics = true,
            Kind::Widget { show: Show::Gpu, .. } => (n.metrics, n.gpu) = (true, true),
            Kind::Widget { show: Show::Net, .. } => (n.metrics, n.net) = (true, true),
            Kind::Widget { show: Show::NowPlaying, .. } => n.playing = true,
            _ => {
                n.apps |= item.steps().any(|s| matches!(s, Step::Volume { op: VolumeOp::ToggleMute, app: Some(_) }));
                n.playing |= is_play_key(item);
                n.devices |= item.steps().any(|s| matches!(s, Step::Device { .. }));
            }
        }
    }
    n
}

#[derive(Default)]
struct Facts {
    master: Option<LevelState>,
    mic: Option<LevelState>,
    brightness: Option<f32>,
    brightness_locked: bool,
    /// Aparelhos de áudio que são os padrões do Windows.
    devices: Vec<String>,
    gpu: Option<f32>,
    net: Option<(f64, f64)>,
    disk: Option<(u64, u64)>,
    battery: Option<(f32, bool)>,
    apps: BTreeMap<String, LevelState>,
    cpu: Option<f32>,
    ram: Option<(u64, u64)>,
    obs: ObsState,
}

fn percent(v: f32) -> String {
    format!("{}%", (v * 100.0).round())
}

/// Quantidade com uma casa e vírgula, como "12,3 MB".
fn size(bytes: f64) -> String {
    let (n, unit) = [(1u64 << 40, "TB"), (1 << 30, "GB"), (1 << 20, "MB"), (1 << 10, "KB")]
        .into_iter()
        .find(|(n, _)| bytes >= *n as f64)
        .unwrap_or((1 << 10, "KB"));
    let v = bytes / n as f64;
    let text = if v >= 100.0 || unit == "KB" { format!("{v:.0} {unit}") } else { format!("{v:.1} {unit}") };
    text.replace('.', ",")
}

/// Um medidor de 0 a 100%, sem casas para não mandar mudanças que ninguém vê.
fn gauge(v: Option<f32>, sub: Option<String>) -> Cell {
    let v = v.map(|v| (v * 100.0).round() / 100.0);
    Cell { value: v, text: Some(v.map_or("…".into(), percent)), sub, ..Cell::default() }
}

fn level(l: Option<&LevelState>, silent: &str) -> Cell {
    Cell {
        value: Some(l.map_or(0.0, |l| l.value)),
        on: l.map(|l| l.muted),
        text: Some(l.map_or_else(|| silent.into(), |l| if l.muted { "Mudo".into() } else { percent(l.value) })),
        off: l.is_none(),
        ..Cell::default()
    }
}

const VOLUME: &[&str] = &["volume", "volume-1", "volume-2", "volume-x", "volume-off"];
const MIC: &[&str] = &["mic", "mic-off"];

/// Alto-falante com mais ou menos ondas, ou microfone cortado.
fn sound_icon(icon: &str, l: Option<&LevelState>) -> Option<&'static str> {
    let l = l?;
    if MIC.contains(&icon) {
        return Some(if l.muted { "mic-off" } else { "mic" });
    }
    VOLUME.contains(&icon).then_some(match l.value {
        _ if l.muted => "volume-x",
        v if v < 0.005 => "volume",
        v if v < 0.5 => "volume-1",
        _ => "volume-2",
    })
}

fn is_play_key(item: &Item) -> bool {
    matches!(&item.kind, Kind::Button { tap, alt, .. } if alt.is_empty() && tap.iter().any(|s| matches!(s, Step::Media { command: Media::PlayPause })))
}

/// Ícone que combina com o estado. Só troca dentro da mesma família: um ícone escolhido pelo usuário fica como está.
fn state_icon(item: &Item, f: &Facts, c: &Config, playing: bool) -> Option<&'static str> {
    let icon = item.icon.as_str();
    let either = |family: &[&str], on: bool, yes, no| family.contains(&icon).then_some(if on { yes } else { no });
    let input = |name: &str| f.obs.inputs.get(name).map(|i| LevelState { value: i.volume, muted: i.muted });
    match &item.kind {
        Kind::Slider { target } | Kind::Knob { target } => match target {
            Level::MasterVolume => sound_icon(icon, f.master.as_ref()),
            Level::App(name) => sound_icon(icon, f.apps.get(&name.to_lowercase())),
            Level::Mic => sound_icon(icon, f.mic.as_ref()),
            Level::Brightness => either(&["sun", "sun-dim"], f.brightness? >= 0.5, "sun", "sun-dim"),
            Level::Obs(name) => sound_icon(icon, input(name).as_ref()),
        },
        Kind::Button { tap, alt, .. } if alt.is_empty() => tap.iter().find_map(|s| match s {
            Step::Volume { op: VolumeOp::ToggleMute, app: None } => sound_icon(icon, f.master.as_ref()),
            Step::Volume { op: VolumeOp::ToggleMute, app: Some(name) } => sound_icon(icon, f.apps.get(&name.to_lowercase())),
            Step::Mic { op: VolumeOp::ToggleMute } => sound_icon(icon, f.mic.as_ref()),
            Step::Media { command: Media::PlayPause } => {
                either(&["play", "pause"], playing, "pause", "play").or(either(&["circle-play", "circle-pause"], playing, "circle-pause", "circle-play"))
            }
            Step::LockProfile => either(&["lock", "lock-open"], c.profile_locked, "lock", "lock-open"),
            Step::Obs { op, name } if f.obs.connected => match op {
                ObsOp::Mute => sound_icon(icon, input(name).as_ref()),
                ObsOp::Record => either(&["circle-dot", "circle-stop"], f.obs.recording, "circle-stop", "circle-dot"),
                ObsOp::Stream => either(&["radio-tower", "circle-stop"], f.obs.streaming, "circle-stop", "radio-tower"),
                ObsOp::PauseRecord => either(&["circle-pause", "circle-play"], f.obs.paused, "circle-play", "circle-pause"),
                ObsOp::Source => either(&["eye", "eye-off"], f.obs.sources.get(name)?.1, "eye", "eye-off"),
                ObsOp::VirtualCam => either(&["video", "video-off"], f.obs.virtual_cam, "video", "video-off"),
                _ => None,
            },
            _ => None,
        }),
        _ => None,
    }
}

/// O estado da tecla com o ícone que ele pede. Teclas sem nada ao vivo devolvem `None`.
fn cell(item: &Item, f: &Facts, c: &Config, live: &Live) -> Option<Cell> {
    let state = state(item, f, c, live);
    let play = is_play_key(item);
    let playing = play && live.playing.lock().unwrap().as_ref().is_some_and(|p| p.playing);
    let active = playing || state.as_ref().is_some_and(|s| s.on == Some(true));
    let icon = if active && !item.icon_on.is_empty() { Some(item.icon_on.as_str()) } else { state_icon(item, f, c, playing) };
    // A tecla de tocar sempre responde, para o ícone também voltar ao normal.
    if state.is_none() && icon.is_none() && !play {
        return None;
    }
    Some(Cell { icon: icon.filter(|i| *i != item.icon).map(Into::into), ..state.unwrap_or_default() })
}

fn state(item: &Item, f: &Facts, c: &Config, live: &Live) -> Option<Cell> {
    let app = |name: &str| f.apps.get(&name.to_lowercase());
    let lit = |on: bool| Some(Cell { on: Some(on), ..Cell::default() });
    match &item.kind {
        Kind::Folder { .. } => None,
        Kind::Slider { target } | Kind::Knob { target } => Some(match target {
            Level::MasterVolume => level(f.master.as_ref(), "Sem áudio"),
            Level::App(name) => level(app(name), "Sem som"),
            Level::Mic => level(f.mic.as_ref(), "Sem microfone"),
            Level::Brightness if f.brightness_locked => Cell { value: f.brightness, text: Some("Travado".into()), ..Cell::default() },
            Level::Brightness => Cell { on: None, ..level(f.brightness.map(|value| LevelState { value, muted: false }).as_ref(), "Sem controle") },
            Level::Obs(name) => {
                let input = f.obs.inputs.get(name).map(|i| LevelState { value: i.volume, muted: i.muted });
                level(input.as_ref(), if f.obs.connected { "Sem fonte" } else { "OBS fechado" })
            }
        }),
        // Uma macro mostra o estado da primeira etapa que tem algum.
        Kind::Button { alt, .. } if !alt.is_empty() => lit(live.flipped.lock().unwrap().contains(&item.id)),
        Kind::Button { tap, .. } => tap.iter().find_map(|s| match s {
            Step::Volume { op: VolumeOp::ToggleMute, app: None } => lit(f.master.is_some_and(|l| l.muted)),
            Step::Volume { op: VolumeOp::ToggleMute, app: Some(name) } => lit(app(name).is_some_and(|l| l.muted)),
            Step::Mic { op: VolumeOp::ToggleMute } => lit(f.mic.is_some_and(|l| l.muted)),
            Step::Device { id, .. } if !id.is_empty() => lit(f.devices.contains(id)),
            Step::LockProfile => lit(c.profile_locked),
            Step::Obs { op, name } => {
                let on = match op {
                    ObsOp::Scene => f.obs.scene == *name,
                    ObsOp::Record => f.obs.recording,
                    ObsOp::Stream => f.obs.streaming,
                    ObsOp::Mute => f.obs.inputs.get(name).is_some_and(|i| i.muted),
                    ObsOp::PauseRecord => f.obs.paused,
                    ObsOp::Source => f.obs.sources.get(name).is_some_and(|(_, on)| *on),
                    ObsOp::VirtualCam => f.obs.virtual_cam,
                    ObsOp::Replay => f.obs.replay,
                    ObsOp::Studio => f.obs.studio,
                    ObsOp::SaveReplay | ObsOp::Transition => false,
                };
                Some(Cell { on: Some(on && f.obs.connected), off: !f.obs.connected, ..Cell::default() })
            }
            _ => None,
        }),
        Kind::Widget { show, minutes } => match show {
            Show::Clock | Show::Analog => None, // Cada tela tem o próprio relógio.
            Show::Cpu => Some(gauge(f.cpu, None)),
            Show::Gpu => Some(gauge(f.gpu, None)),
            Show::Ram => f.ram.map(|(used, total)| gauge(Some(used as f32 / total as f32), Some(size(used as f64)))),
            Show::Disk => f.disk.map(|(free, total)| {
                gauge(Some(1.0 - free as f32 / total as f32), Some(format!("{} livres", size(free as f64))))
            }),
            Show::Battery => Some(match f.battery {
                Some((v, plugged)) => gauge(Some(v), Some(if plugged { "Na tomada" } else { "Na bateria" }.into())),
                None => Cell { off: true, text: Some("—".into()), sub: Some("Sem bateria".into()), ..Cell::default() },
            }),
            Show::Net => Some(match f.net {
                Some((down, up)) => Cell { text: Some(format!("{}/s", size(down))), sub: Some(format!("↑ {}/s", size(up))), ..Cell::default() },
                None => Cell { text: Some("…".into()), ..Cell::default() },
            }),
            Show::Counter => {
                let n = live.counters.lock().unwrap().get(&item.id).copied().unwrap_or(0);
                Some(Cell { text: Some(n.to_string()), ..Cell::default() })
            }
            Show::Stopwatch => {
                let (passed, since) = match live.timers.lock().unwrap().get(&item.id) {
                    Some(Timer::Up(since)) => (since.elapsed(), Some(*since)),
                    Some(Timer::Stopped(d)) => (*d, None),
                    _ => (Duration::ZERO, None),
                };
                Some(Cell { left: Some(passed.as_millis() as u64), up: true, run: since.is_some(), ends: since, ..Cell::default() })
            }
            Show::Timer => {
                let full = Duration::from_secs(*minutes as u64 * 60);
                let (left, ends, done) = match live.timers.lock().unwrap().get(&item.id) {
                    None | Some(Timer::Up(_) | Timer::Stopped(_)) => (full, None, false),
                    Some(Timer::Running(ends)) => (ends.saturating_duration_since(Instant::now()), Some(*ends), false),
                    Some(Timer::Paused(left)) => (*left, None, false),
                    Some(Timer::Done) => (Duration::ZERO, None, true),
                };
                Some(Cell { left: Some(left.as_millis() as u64), run: ends.is_some(), ends, on: Some(done), ..Cell::default() })
            }
            Show::NowPlaying => Some(match &*live.playing.lock().unwrap() {
                None => Cell { off: true, text: Some("Nada tocando".into()), ..Cell::default() },
                Some(p) => Cell {
                    on: Some(p.playing),
                    text: Some(p.title.clone()),
                    sub: Some(p.artist.clone()),
                    art: p.cover.as_ref().map(|(h, _)| h.clone()),
                    ..Cell::default()
                },
            }),
        },
    }
}

/// Marca os timers que chegaram ao fim. Devolve se algum acabou agora e quando acaba o próximo.
fn finish_timers(live: &Live, c: &Config) -> (bool, Option<Instant>) {
    let mut timers = live.timers.lock().unwrap();
    timers.retain(|id, _| c.item(id).is_some());
    let now = Instant::now();
    let mut rang = false;
    let mut next = None;
    for t in timers.values_mut() {
        if let Timer::Running(ends) = *t {
            if ends <= now {
                *t = Timer::Done;
                rang = true;
            } else {
                next = Some(next.map_or(ends, |n: Instant| n.min(ends)));
            }
        }
    }
    (rang, next)
}

pub fn run(handle: AppHandle, rx: Receiver<()>) {
    let app = handle.state::<App>();
    let live = &app.live;
    let mut cpu = Cpu::default();
    let mut gpu: Option<Gpu> = None;
    let mut net = Net::default();
    let mut watching_light = false;
    let mut facts = Facts::default();
    let mut sampled: Option<Instant> = None;
    let mut player: Option<Player> = None;
    let mut watching_apps = false;
    loop {
        let (needs, (rang, timer)) = {
            let c = app.config();
            let watched = live.watched.lock().unwrap();
            (needs(&c, &watched), finish_timers(live, &c))
        };
        if rang {
            deck_windows::beep();
        }
        if needs.apps != watching_apps {
            watching_apps = needs.apps;
            app.audio().watch_apps(watching_apps);
        }
        if needs.playing != player.is_some() {
            player = needs.playing.then(|| watch_player(&handle));
            if player.is_none() {
                *live.playing.lock().unwrap() = None;
            }
        }
        if !needs.metrics {
            (cpu, gpu, net, sampled) = (Cpu::default(), None, Net::default(), None);
        } else if sampled.is_none_or(|t| t.elapsed() >= SAMPLE) {
            sampled = Some(Instant::now());
            (facts.cpu, facts.ram) = (cpu.sample(), deck_windows::ram());
            (facts.disk, facts.battery) = (deck_windows::disk(), deck_windows::battery());
            facts.gpu = match &gpu {
                Some(g) if needs.gpu => g.sample(),
                _ => {
                    gpu = if needs.gpu { Gpu::open() } else { None };
                    None
                }
            };
            facts.net = if needs.net { net.sample() } else { None };
        }
        if needs.brightness != watching_light {
            watching_light = needs.brightness;
            if watching_light {
                app.brightness().refresh();
            }
        }
        if needs.any {
            facts.master = app.audio().get(Target::Master).ok();
            facts.mic = app.audio().get(Target::Mic).ok();
            (facts.brightness, facts.brightness_locked) = (app.brightness().get(), app.brightness().locked());
            let devices = if needs.devices { app.audio().devices().unwrap_or_default() } else { Vec::new() };
            facts.devices = devices.into_iter().filter(|d| d.active).map(|d| d.id).collect();
            facts.apps = if needs.apps { app.audio().apps().unwrap_or_default() } else { BTreeMap::new() };
            facts.obs = app.obs().state();
            send(&handle, &app, &facts);
        }

        let next = [sampled.map(|t| t + SAMPLE), timer].into_iter().flatten().min();
        let wait = next.map_or(FOREVER, |t| t.saturating_duration_since(Instant::now()));
        match rx.recv_timeout(wait) {
            Ok(()) => while rx.try_recv().is_ok() {},
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn send(handle: &AppHandle, app: &App, facts: &Facts) {
    let mut out = Vec::new();
    {
        let c = app.config();
        for (surface, w) in app.live.watched.lock().unwrap().iter_mut() {
            let mut items = BTreeMap::new();
            for item in visible(&c, &w.page) {
                let Some(now) = cell(item, facts, &c, &app.live) else { continue };
                if !w.sent.get(&item.id).is_some_and(|old| old.same(&now)) {
                    w.sent.insert(item.id.clone(), now.clone());
                    items.insert(item.id.clone(), now);
                }
            }
            let full = std::mem::take(&mut w.fresh);
            if full || !items.is_empty() {
                out.push((surface.clone(), json!({ "items": items, "full": full })));
            }
        }
    }
    for (surface, body) in out {
        match remote::device_of(&surface) {
            Some(device) => remote::send(handle, Some(device), "state", &body),
            None => windows::report(handle.emit_to(surface.as_str(), "state", body)),
        }
    }
}

fn watch_player(handle: &AppHandle) -> Player {
    let handle = handle.clone();
    Player::start(move |track| {
        let live = &handle.state::<App>().live;
        *live.playing.lock().unwrap() = track.map(|t| Playing {
            title: t.title,
            artist: t.artist,
            playing: t.playing,
            cover: t.cover.filter(|b| commands::image_type(b).is_some()).map(|b| (hash(&b), b)),
        });
        live.poke();
    })
}

pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

// ---- troca automática de perfil ----

/// Só pede avisos de foco ao Windows se algum perfil tem regra.
pub fn watch_focus(handle: &AppHandle) {
    if handle.state::<App>().config().profiles.iter().all(|p| p.apps.is_empty()) {
        return;
    }
    let handle = handle.clone();
    deck_windows::watch_focus(move |exe| {
        let app = handle.state::<App>();
        // Com o editor aberto, trocar mudaria o perfil que está sendo editado.
        if handle.get_webview_window(windows::EDITOR).is_some() {
            return;
        }
        let target = next_profile(&app.config(), &mut app.live.base.lock().unwrap(), exe);
        if let Some(id) = target {
            windows::report(commands::activate_profile(&handle, &id, false));
        }
    });
}

/// Perfil a ativar quando `exe` recebe o foco. `base` guarda para onde voltar.
fn next_profile(c: &Config, base: &mut Option<String>, exe: &str) -> Option<String> {
    if c.profile_locked {
        return None;
    }
    let hit = c.profiles.iter().find(|p| p.apps.iter().any(|a| a.eq_ignore_ascii_case(exe)));
    let target = match hit {
        Some(p) => {
            if p.id != c.active_profile && base.is_none() {
                *base = Some(c.active_profile.clone());
            }
            p.id.clone()
        }
        None => base.take().filter(|b| c.profiles.iter().any(|p| p.id == *b))?,
    };
    (target != c.active_profile).then_some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        let mut c = Config::default();
        for (id, exe) in [("obs", "obs64.exe"), ("jogo", "jogo.exe")] {
            let mut p = c.profiles[0].clone().with_new_ids(id);
            p.apps = vec![exe.into()];
            c.profiles.push(p);
        }
        c
    }

    #[test]
    fn perfil_segue_o_programa_e_volta_ao_escolhido() {
        let (mut c, mut base) = (config(), None);
        let mut focus = |c: &mut Config, exe: &str| {
            let next = next_profile(c, &mut base, exe);
            c.active_profile = next.clone().unwrap_or(c.active_profile.clone());
            next
        };
        assert_eq!(focus(&mut c, "chrome.exe"), None);
        assert_eq!(focus(&mut c, "OBS64.exe").as_deref(), Some("obs"));
        assert_eq!(focus(&mut c, "jogo.exe").as_deref(), Some("jogo"));
        assert_eq!(focus(&mut c, "chrome.exe").as_deref(), Some("main"), "volta ao escolhido, não ao anterior");
        assert_eq!(focus(&mut c, "notepad.exe"), None);
        c.profile_locked = true;
        assert_eq!(focus(&mut c, "obs64.exe"), None);
    }

    #[test]
    fn timer_inicia_pausa_continua_e_zera() {
        let live = Live::new(std::sync::mpsc::channel().0, std::env::temp_dir().join(format!("deck-{:?}.json", std::thread::current().id())));
        let state = || live.timers.lock().unwrap().get("t").copied();
        live.press_timer("t", 1, false);
        assert!(matches!(state(), Some(Timer::Running(_))));
        live.press_timer("t", 1, false);
        assert!(matches!(state(), Some(Timer::Paused(d)) if d > Duration::from_secs(59)));
        live.press_timer("t", 1, false);
        live.press_timer("t", 1, true);
        assert!(state().is_none());
    }

    #[test]
    fn timer_andando_nao_gera_envio_e_obs_fechado_fica_indisponivel() {
        let ends = Some(Instant::now());
        let a = Cell { left: Some(5000), run: true, ends, ..Cell::default() };
        assert!(a.same(&Cell { left: Some(4000), ..a.clone() }));
        assert!(!a.same(&Cell { run: false, ends: None, ..a.clone() }));

        let (c, live) = (Config::default(), Live::new(std::sync::mpsc::channel().0, std::env::temp_dir().join(format!("deck-{:?}.json", std::thread::current().id()))));
        let mut item = c.profiles[0].pages[0].items[0].clone();
        item.kind = Kind::Button { tap: vec![Step::Obs { op: ObsOp::Record, name: String::new() }], hold: vec![], alt: vec![] };
        let mut f = Facts::default();
        assert!(cell(&item, &f, &c, &live).unwrap().off);
        f.obs = ObsState { connected: true, recording: true, ..ObsState::default() };
        assert_eq!(cell(&item, &f, &c, &live).unwrap().on, Some(true));
    }

    #[test]
    fn so_acompanha_o_que_a_pagina_visivel_usa() {
        let mut c = Config::default();
        c.profiles[0].pages[1].items[0].kind = Kind::Widget { show: Show::Cpu, minutes: 5 };
        let live = Live::new(std::sync::mpsc::channel().0, std::env::temp_dir().join(format!("deck-{:?}.json", std::thread::current().id())));
        live.watch("deck", Some("home"));
        assert!(!needs(&c, &live.watched.lock().unwrap()).metrics);
        live.watch("deck", Some("windows"));
        assert!(needs(&c, &live.watched.lock().unwrap()).metrics);
        live.watch("deck", None);
        assert!(!needs(&c, &live.watched.lock().unwrap()).any);
    }

    #[test]
    fn contador_sobrevive_e_cronometro_continua() {
        let file = std::env::temp_dir().join(format!("deck-contador-{}.json", std::process::id()));
        let open = || Live::new(std::sync::mpsc::channel().0, file.clone());
        let live = open();
        live.count("c", false).unwrap();
        live.count("c", false).unwrap();
        assert_eq!(open().counters.lock().unwrap().get("c"), Some(&2));
        live.count("c", true).unwrap();
        assert!(open().counters.lock().unwrap().is_empty());
        let _ = std::fs::remove_file(&file);

        assert!(live.resting(), "ninguém tocou ainda");
        live.press_stopwatch("s", false);
        assert!(!live.resting(), "um cronômetro andando não pode se perder");
        std::thread::sleep(Duration::from_millis(30));
        live.press_stopwatch("s", false);
        let stopped = |l: &Live| matches!(l.timers.lock().unwrap().get("s"), Some(Timer::Stopped(d)) if *d >= Duration::from_millis(30));
        assert!(stopped(&live));
        live.press_stopwatch("s", false);
        live.press_stopwatch("s", false);
        assert!(stopped(&live), "continua de onde parou");
        assert!(live.flip("k") && !live.flip("k"));
        live.settle("k", false);
        assert!(live.flip("k"));
        live.settle("k", true);
        assert!(live.flip("k"), "a falha desfez o toque");
        live.settle("k", false);
        live.settle("k", true); // Segurar não muda o estado, então a falha dele também não.
        assert!(!live.flip("k"));
    }

    #[test]
    fn icone_segue_o_estado_e_respeita_o_do_usuario() {
        let live = Live::new(std::sync::mpsc::channel().0, std::env::temp_dir().join("deck-icone.json"));
        let c = Config::default();
        let key = |icon: &str, step: Step| Item { icon: icon.into(), kind: Kind::Button { tap: vec![step], hold: vec![], alt: vec![] }, ..c.profiles[0].pages[0].items[0].clone() };
        let mut f = Facts { mic: Some(LevelState { value: 0.8, muted: false }), master: Some(LevelState { value: 0.3, muted: false }), ..Facts::default() };
        let now = |i: &Item, f: &Facts| cell(i, f, &c, &live).unwrap().icon;

        let mic = key("mic", Step::Mic { op: VolumeOp::ToggleMute });
        let mute = key("volume-x", Step::Volume { op: VolumeOp::ToggleMute, app: None });
        assert_eq!((now(&mic, &f), now(&mute, &f).as_deref()), (None, Some("volume-1")));
        f.mic = Some(LevelState { value: 0.8, muted: true });
        f.master = Some(LevelState { value: 0.3, muted: true });
        assert_eq!((now(&mic, &f).as_deref(), now(&mute, &f)), (Some("mic-off"), None));

        let own = Item { icon: "img:abc".into(), ..mic.clone() };
        assert_eq!(now(&own, &f), None, "imagem do usuário não é trocada sozinha");
        let chosen = Item { icon_on: "ghost".into(), ..own };
        assert_eq!(now(&chosen, &f).as_deref(), Some("ghost"));
        f.mic = Some(LevelState { value: 0.8, muted: false });
        assert_eq!(now(&chosen, &f), None);

        let play = key("play", Step::Media { command: Media::PlayPause });
        assert_eq!(now(&play, &f), None);
        assert_eq!(cell(&play, &f, &c, &live).unwrap().on, None, "a tecla de tocar não escurece");
        *live.playing.lock().unwrap() = Some(Playing { title: String::new(), artist: String::new(), playing: true, cover: None });
        assert_eq!(now(&play, &f).as_deref(), Some("pause"));
        let plain = key("folder", Step::Back);
        assert!(cell(&plain, &f, &c, &live).is_none());
    }

    #[test]
    fn tamanhos_e_knobs_da_faixa() {
        assert_eq!((size(0.0), size(1.5e6), size(5.5e11)), ("0 KB".into(), "1,4 MB".into(), "512 GB".into()));
        let mut c = Config::default();
        c.profiles[0].dials.truncate(1);
        assert!(visible(&c, "windows").any(|i| i.id == "main-d0"), "a faixa aparece em qualquer página");
    }
}
