use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const VERSION: u32 = 3;
pub const MAX_GRID: u8 = 12;
pub const MAX_DELAY_MS: u32 = 60_000;
/// Cor de fábrica das teclas na versão 1 do formato.
const OLD_COLOR: &str = "#d9dde3";
const PALETTE: [&str; 7] = ["#7a5bd6", "#2a45f0", "#e0268c", "#3aa878", "#f5c542", "#2f8fe5", "#17181b"];

/// Knobs da faixa, como no aparelho físico.
pub const MAX_DIALS: usize = 4;
/// Ícones além do principal.
pub const MAX_EXTRA_ICONS: usize = 3;
pub const MAX_TIMER_MIN: u16 = 24 * 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub version: u32,
    pub active_profile: String,
    /// Atalho global que mostra ou esconde o deck flutuante.
    pub hotkey: String,
    /// Última posição do deck flutuante, em pixels físicos.
    #[serde(default)]
    pub deck_pos: Option<(i32, i32)>,
    /// Trava o perfil atual: a troca automática deixa de agir.
    #[serde(default)]
    pub profile_locked: bool,
    #[serde(default)]
    pub obs: ObsSettings,
    pub profiles: Vec<Profile>,
}

/// A senha fica no Gerenciador de Credenciais do Windows, nunca aqui.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsSettings {
    pub enabled: bool,
    pub port: u16,
}

impl Default for ObsSettings {
    fn default() -> Self {
        ObsSettings { enabled: false, port: 4455 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub home: String,
    /// Executáveis que ativam este perfil quando recebem o foco, como `obs64.exe`.
    #[serde(default)]
    pub apps: Vec<String>,
    pub pages: Vec<Page>,
    /// Knobs da faixa, visíveis em todas as páginas. São itens do tipo `Knob`.
    #[serde(default)]
    pub dials: Vec<Item>,
    /// Mostra a faixa no deck. Escondida, os knobs continuam guardados.
    #[serde(default = "yes")]
    pub strip: bool,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub id: String,
    pub name: String,
    pub cols: u8,
    pub rows: u8,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
    #[serde(default)]
    pub label: String,
    /// Nome de um ícone embutido ou `img:<hash>`.
    #[serde(default)]
    pub icon: String,
    /// Outros ícones, desenhados junto do primeiro.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub icons: Vec<String>,
    /// Ícone que toma o lugar do principal enquanto a tecla está ativa. Vazio, a troca é automática.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon_on: String,
    pub color: String,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Kind {
    Button {
        #[serde(default)]
        tap: Vec<Step>,
        #[serde(default)]
        hold: Vec<Step>,
        /// Com etapas aqui, os toques alternam entre `tap` e `alt`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        alt: Vec<Step>,
    },
    Folder {
        page: String,
    },
    Slider {
        target: Level,
    },
    Knob {
        target: Level,
    },
    Widget {
        show: Show,
        /// Duração do timer.
        #[serde(default = "default_minutes")]
        minutes: u16,
    },
}

fn default_minutes() -> u16 {
    5
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Show {
    Cpu,
    Ram,
    Clock,
    Timer,
    NowPlaying,
    Analog,
    Stopwatch,
    Counter,
    Gpu,
    Net,
    Disk,
    Battery,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    MasterVolume,
    /// Volume de um programa, pelo nome do executável.
    App(String),
    /// Microfone padrão do Windows.
    Mic,
    /// Brilho dos monitores que aceitam controle pelo cabo.
    Brightness,
    /// Volume de uma fonte do OBS.
    Obs(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Step {
    Open {
        target: String,
        #[serde(default)]
        args: String,
    },
    Hotkey {
        keys: String,
    },
    Text {
        text: String,
    },
    Media {
        command: Media,
    },
    Volume {
        op: VolumeOp,
        /// Sem programa, vale para o volume geral.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        app: Option<String>,
    },
    Mic {
        op: VolumeOp,
    },
    /// Coloca um nível em um valor, ou soma a ele quando `relative`.
    Level {
        target: Level,
        /// Em pontos percentuais.
        value: i16,
        #[serde(default)]
        relative: bool,
    },
    /// Troca a saída ou a entrada de áudio padrão. Sem `id`, vai para a próxima saída.
    Device {
        #[serde(default)]
        id: String,
        #[serde(default)]
        name: String,
    },
    /// Toca um arquivo de som. Tocar de novo para o som.
    Sound {
        file: String,
        #[serde(default = "full")]
        volume: u8,
    },
    StopSounds,
    System {
        op: SystemOp,
    },
    /// Age na janela em uso, ou nas janelas de um programa.
    Window {
        op: WindowOp,
        #[serde(default)]
        app: String,
    },
    Mouse {
        op: MouseOp,
    },
    /// Chama um endereço, para automações como o Home Assistant.
    Web {
        url: String,
        #[serde(default)]
        method: Method,
        #[serde(default)]
        body: String,
    },
    Obs {
        op: ObsOp,
        /// Cena ou fonte, quando a ação precisa de uma.
        #[serde(default)]
        name: String,
    },
    Page {
        page: String,
    },
    Back,
    Profile {
        profile: String,
    },
    /// Trava ou destrava a troca automática.
    LockProfile,
    Delay {
        ms: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Media {
    PlayPause,
    Next,
    Previous,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VolumeOp {
    Up,
    Down,
    ToggleMute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObsOp {
    Scene,
    Record,
    Stream,
    Mute,
    PauseRecord,
    /// Mostra ou esconde uma fonte da cena atual.
    Source,
    VirtualCam,
    Replay,
    SaveReplay,
    Studio,
    /// Leva a prévia ao ar no modo estúdio.
    Transition,
}

fn full() -> u8 {
    100
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SystemOp {
    Lock,
    ScreenOff,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowOp {
    Focus,
    Close,
    Minimize,
    Maximize,
    /// Liga ou desliga o "sempre visível".
    Pin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MouseOp {
    Left,
    Right,
    Middle,
    Double,
    ScrollUp,
    ScrollDown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Method {
    #[default]
    Get,
    Post,
    Put,
}

impl Item {
    pub fn steps(&self) -> impl Iterator<Item = &Step> {
        let (tap, hold, alt): (&[Step], &[Step], &[Step]) = match &self.kind {
            Kind::Button { tap, hold, alt } => (tap, hold, alt),
            _ => (&[], &[], &[]),
        };
        tap.iter().chain(hold).chain(alt)
    }

    fn all_icons(&self) -> impl Iterator<Item = &str> {
        [&self.icon, &self.icon_on].into_iter().chain(&self.icons).map(String::as_str)
    }

    /// Páginas que esta tecla abre.
    fn links(&self) -> impl Iterator<Item = &str> {
        let folder = match &self.kind {
            Kind::Folder { page } => Some(page.as_str()),
            _ => None,
        };
        folder.into_iter().chain(self.steps().filter_map(|s| match s {
            Step::Page { page } => Some(page.as_str()),
            _ => None,
        }))
    }

    fn check_looks(&self) -> Result<(), String> {
        if !valid_color(&self.color) {
            return Err(format!("\"{}\" tem uma cor inválida", self.label));
        }
        if self.icons.len() > MAX_EXTRA_ICONS {
            return Err(format!("\"{}\" tem ícones demais", self.label));
        }
        if !self.all_icons().all(valid_icon) {
            return Err(format!("\"{}\" tem um ícone inválido", self.label));
        }
        Ok(())
    }
}

fn valid_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_icon(icon: &str) -> bool {
    let name = icon.strip_prefix("img:").unwrap_or(icon);
    name.len() <= 64 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn is_web(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    url.starts_with("http://") || url.starts_with("https://")
}

impl Page {
    fn validate(&self) -> Result<(), String> {
        if !(1..=MAX_GRID).contains(&self.cols) || !(1..=MAX_GRID).contains(&self.rows) {
            return Err(format!("A página \"{}\" precisa ter de 1 a {MAX_GRID} linhas e colunas", self.name));
        }
        let mut cells: HashMap<(u16, u16), &str> = HashMap::new();
        for it in &self.items {
            let (x, y, w, h) = (it.x as u16, it.y as u16, it.w as u16, it.h as u16);
            if w == 0 || h == 0 || x + w > self.cols as u16 || y + h > self.rows as u16 {
                return Err(format!("\"{}\" está fora da grade", it.label));
            }
            it.check_looks()?;
            for cx in x..x + w {
                for cy in y..y + h {
                    if let Some(other) = cells.insert((cx, cy), &it.label) {
                        return Err(format!("\"{}\" está em cima de \"{other}\"", it.label));
                    }
                }
            }
        }
        Ok(())
    }
}

/// Knobs que um perfil ganha ao ser criado ou ao vir da versão anterior.
pub fn default_dials(profile: &str) -> Vec<Item> {
    let dial = |n: u8, label: &str, icon: &str, color: &str, target| Item {
        id: format!("{profile}-d{n}"),
        x: n,
        y: 0,
        w: 1,
        h: 1,
        label: label.into(),
        icon: icon.into(),
        icons: vec![],
        icon_on: String::new(),
        color: color.into(),
        kind: Kind::Knob { target },
    };
    vec![
        dial(0, "Volume", "volume-2", "#2f7bff", Level::MasterVolume),
        dial(1, "Microfone", "mic", "#8b5cf6", Level::Mic),
        dial(2, "Spotify", "music", "#1db954", Level::App("spotify.exe".into())),
        dial(3, "Brilho", "sun", "#f5c542", Level::Brightness),
    ]
}

/// Tecla que volta para a página anterior.
fn back_key(id: String, x: u8, y: u8) -> Item {
    Item {
        id,
        x,
        y,
        w: 1,
        h: 1,
        label: "Voltar".into(),
        icon: "arrow-left".into(),
        icons: vec![],
        icon_on: String::new(),
        color: "#17181b".into(),
        kind: Kind::Button { tap: vec![Step::Back], hold: vec![], alt: vec![] },
    }
}

impl Profile {
    /// Knobs que aparecem no deck agora.
    pub fn shown_dials(&self) -> &[Item] {
        if self.strip { &self.dials } else { &[] }
    }

    /// Dá para sair da página pelas teclas dela: há um Voltar, ou elas levam ao início.
    /// A mesma conta existe em ui/src/lib/pages.js.
    pub fn has_exit(&self, page: &str) -> bool {
        let items = |id: &str| self.pages.iter().find(|p| p.id == id).map_or(&[][..], |p| &p.items);
        if items(page).iter().flat_map(Item::steps).any(|s| *s == Step::Back) {
            return true;
        }
        let (mut seen, mut next) = (HashSet::new(), vec![page]);
        while let Some(id) = next.pop() {
            if id == self.home {
                return true;
            }
            if seen.insert(id) {
                next.extend(items(id).iter().flat_map(Item::links));
            }
        }
        false
    }

    /// Coloca uma tecla Voltar nas páginas que não têm saída e têm espaço.
    fn add_exits(&mut self) {
        for n in 0..self.pages.len() {
            if self.has_exit(&self.pages[n].id) {
                continue;
            }
            let used: HashSet<&str> = self.items().map(|i| i.id.as_str()).collect();
            let page = &self.pages[n];
            let taken = |x: u8, y: u8| page.items.iter().any(|i| (i.x..i.x.saturating_add(i.w)).contains(&x) && (i.y..i.y.saturating_add(i.h)).contains(&y));
            let spot = (0..page.rows).flat_map(|y| (0..page.cols).map(move |x| (x, y))).find(|&(x, y)| !taken(x, y));
            let id = format!("{}-voltar", page.id);
            if let (Some((x, y)), false) = (spot, used.contains(id.as_str())) {
                self.pages[n].items.push(back_key(id, x, y));
            }
        }
    }

    /// Todas as teclas e knobs do perfil.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.pages.iter().flat_map(|p| &p.items).chain(&self.dials)
    }

    fn validate(&self) -> Result<(), String> {
        if self.dials.len() > MAX_DIALS {
            return Err(format!("O perfil \"{}\" tem mais de {MAX_DIALS} knobs na faixa", self.name));
        }
        for d in &self.dials {
            d.check_looks()?;
            if !matches!(d.kind, Kind::Knob { .. }) {
                return Err(format!("\"{}\" não é um knob e está na faixa", d.label));
            }
        }
        let pages: HashSet<&str> = self.pages.iter().map(|p| p.id.as_str()).collect();
        if !pages.contains(self.home.as_str()) {
            return Err(format!("O perfil \"{}\" não tem página inicial", self.name));
        }
        for page in &self.pages {
            page.validate()?;
            for it in &page.items {
                if let Kind::Folder { page } = &it.kind {
                    if !pages.contains(page.as_str()) {
                        return Err(format!("A pasta \"{}\" aponta para uma página que não existe", it.label));
                    }
                }
                if let Kind::Widget { minutes, .. } = &it.kind {
                    if !(1..=MAX_TIMER_MIN).contains(minutes) {
                        return Err(format!("O timer \"{}\" precisa ter de 1 minuto a 24 horas", it.label));
                    }
                }
                for step in it.steps() {
                    match step {
                        Step::Page { page } if !pages.contains(page.as_str()) => {
                            return Err(format!("\"{}\" abre uma página que não existe", it.label));
                        }
                        Step::Level { value, .. } if !(-100..=100).contains(value) => {
                            return Err(format!("\"{}\" usa um nível fora de 100%", it.label));
                        }
                        Step::Web { url, .. } if !url.is_empty() && !is_web(url) => {
                            return Err(format!("\"{}\" precisa de um endereço que comece com http:// ou https://", it.label));
                        }
                        Step::Delay { ms } if *ms > MAX_DELAY_MS => {
                            return Err(format!("\"{}\" tem uma pausa maior que 60 segundos", it.label));
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }

    /// Ações que afetam o PC, listadas para o usuário antes de aceitar um perfil importado.
    pub fn risks(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        // A barra conta mesmo escondida: quem importa pode mostrá-la depois.
        for it in self.pages.iter().flat_map(|p| &p.items).chain(&self.dials) {
            let name = if it.label.is_empty() { "Tecla sem nome" } else { &it.label };
            match &it.kind {
                Kind::Slider { target } | Kind::Knob { target } => match target {
                    Level::Mic => out.push(format!("{name}: ajusta ou muta o microfone")),
                    Level::Obs(which) => out.push(format!("{name}: ajusta ou muta uma fonte no OBS {which}").trim_end().to_string()),
                    Level::MasterVolume | Level::App(_) | Level::Brightness => {}
                },
                Kind::Button { .. } | Kind::Folder { .. } | Kind::Widget { .. } => {}
            }
            for step in it.steps() {
                // Sem `_`: uma ação nova só compila depois de decidir se ela merece aviso.
                match step {
                    Step::Open { target, args } => out.push(format!("{name}: abre {target} {args}").trim_end().to_string()),
                    Step::Text { text } => out.push(format!("{name}: digita \"{text}\"")),
                    Step::Hotkey { keys } => out.push(format!("{name}: envia o atalho {keys}")),
                    Step::Web { url, method, body } => {
                        let verb = match method {
                            Method::Get => "chama",
                            Method::Post => "envia dados (POST) para",
                            Method::Put => "envia dados (PUT) para",
                        };
                        let body = if body.is_empty() { String::new() } else { format!(": {body}") };
                        out.push(format!("{name}: {verb} o endereço {url}{body}"));
                    }
                    Step::System { op } => out.push(format!("{name}: {}", match op {
                        SystemOp::Lock => "bloqueia o PC",
                        SystemOp::ScreenOff => "apaga a tela do PC",
                        SystemOp::Sleep => "suspende o PC",
                        SystemOp::SignOut => "encerra a sessão do Windows",
                        SystemOp::Restart => "reinicia o PC",
                        SystemOp::ShutDown => "desliga o PC",
                    })),
                    Step::Window { op: WindowOp::Close, app } => {
                        out.push(format!("{name}: fecha {}", if app.is_empty() { "a janela em uso" } else { app }));
                    }
                    Step::Mouse { .. } => out.push(format!("{name}: usa o mouse")),
                    Step::Sound { file, .. } => out.push(format!("{name}: toca o arquivo {file}")),
                    Step::Mic { .. } => out.push(format!("{name}: liga, desliga ou ajusta o microfone")),
                    Step::Level { target: Level::Mic, .. } => out.push(format!("{name}: ajusta o microfone")),
                    Step::Level { target: Level::Obs(which), .. } => out.push(format!("{name}: ajusta uma fonte no OBS {which}").trim_end().to_string()),
                    Step::Device { .. } => out.push(format!("{name}: troca o aparelho de áudio")),
                    Step::Obs { op, name: which } => out.push(format!("{name}: {} no OBS {which}", match op {
                        ObsOp::Stream => "inicia ou encerra a transmissão",
                        ObsOp::Record => "inicia ou encerra a gravação",
                        ObsOp::PauseRecord => "pausa a gravação",
                        ObsOp::Scene => "troca a cena",
                        ObsOp::Source => "mostra ou esconde uma fonte",
                        ObsOp::Mute => "liga ou desliga o som de uma fonte",
                        ObsOp::VirtualCam => "liga ou desliga a câmera virtual",
                        ObsOp::Replay => "liga ou desliga o buffer de replay",
                        ObsOp::SaveReplay => "salva o replay",
                        ObsOp::Studio => "liga ou desliga o modo estúdio",
                        ObsOp::Transition => "leva a prévia ao ar",
                    }).trim_end().to_string()),
                    // Só mudam o que se vê ou se ouve no próprio PC, ou o próprio deck.
                    Step::Window { op: WindowOp::Focus | WindowOp::Minimize | WindowOp::Maximize | WindowOp::Pin, .. }
                    | Step::Media { .. }
                    | Step::Volume { .. }
                    | Step::Level { target: Level::MasterVolume | Level::App(_) | Level::Brightness, .. }
                    | Step::StopSounds
                    | Step::Page { .. }
                    | Step::Back
                    | Step::Profile { .. }
                    | Step::LockProfile
                    | Step::Delay { .. } => {}
                }
            }
        }
        // Uma tecla pode repetir a mesma ação no toque, no segundo toque e ao segurar.
        let mut seen = HashSet::new();
        out.retain(|r| seen.insert(r.clone()));
        out
    }

    /// Troca todos os ids, para um perfil importado não colidir com os existentes.
    /// Trocas para outros perfis são removidas, porque o destino não veio junto.
    pub fn with_new_ids(mut self, prefix: &str) -> Profile {
        let map: HashMap<String, String> =
            self.pages.iter().enumerate().map(|(i, p)| (p.id.clone(), format!("{prefix}-p{i}"))).collect();
        let swap = |id: &mut String| {
            if let Some(new) = map.get(id) {
                *id = new.clone();
            }
        };
        self.id = prefix.to_string();
        self.apps.clear(); // Um perfil recebido não se ativa sozinho.
        swap(&mut self.home);
        let mut n = 0;
        for page in &mut self.pages {
            swap(&mut page.id);
            for it in &mut page.items {
                it.id = format!("{prefix}-i{n}");
                n += 1;
                match &mut it.kind {
                    Kind::Folder { page } => swap(page),
                    Kind::Button { tap, hold, alt } => {
                        for steps in [tap, hold, alt] {
                            steps.retain(|s| !matches!(s, Step::Profile { .. }));
                            for s in steps.iter_mut() {
                                if let Step::Page { page } = s {
                                    swap(page);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        for (i, d) in self.dials.iter_mut().enumerate() {
            d.id = format!("{prefix}-d{i}");
        }
        self
    }

    pub fn images(&self) -> HashSet<&str> {
        self.items().flat_map(Item::all_icons).filter_map(|i| i.strip_prefix("img:")).collect()
    }
}

impl Config {
    /// Traz uma configuração de versão anterior para a atual.
    /// A 1 não tinha knobs na faixa, e até a 2 quem voltava de página era uma seta fora das teclas.
    pub fn upgrade(mut self) -> Config {
        if self.version == 1 {
            let fresh = Config::default();
            for p in &mut self.profiles {
                if p.dials.is_empty() {
                    p.dials = default_dials(&p.id);
                }
                // O cinza que vinha de fábrica dá lugar às cores novas. Cor escolhida pelo usuário fica.
                for it in p.pages.iter_mut().flat_map(|g| &mut g.items).filter(|it| it.color == OLD_COLOR) {
                    let by_place = PALETTE[(it.x as usize + it.y as usize * 3) % PALETTE.len()];
                    it.color = fresh.item(&it.id).map_or(by_place.into(), |i| i.color.clone());
                }
            }
            self.version = 2;
        }
        if self.version == 2 {
            self.profiles.iter_mut().for_each(Profile::add_exits);
            self.version = VERSION;
        }
        self
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!("Versão de configuração não suportada: {}", self.version));
        }
        let profiles: HashSet<&str> = self.profiles.iter().map(|p| p.id.as_str()).collect();
        if !profiles.contains(self.active_profile.as_str()) {
            return Err("O perfil ativo não existe".into());
        }
        let mut ids = HashSet::new();
        for p in &self.profiles {
            let page_ids = p.pages.iter().map(|x| &x.id);
            let item_ids = p.items().map(|x| &x.id);
            for id in std::iter::once(&p.id).chain(page_ids).chain(item_ids) {
                if id.is_empty() || !ids.insert(id) {
                    return Err(format!("Identificador vazio ou repetido: \"{id}\""));
                }
            }
            p.validate()?;
            for it in p.pages.iter().flat_map(|x| &x.items) {
                for s in it.steps() {
                    if let Step::Profile { profile } = s {
                        if !profiles.contains(profile.as_str()) {
                            return Err(format!("\"{}\" troca para um perfil que não existe", it.label));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.profiles.iter().flat_map(Profile::items).find(|i| i.id == id)
    }
}

impl Default for Config {
    fn default() -> Self {
        let button = |id: &str, x, y, label: &str, icon: &str, color: &str, step: Step| Item {
            id: id.into(),
            x,
            y,
            w: 1,
            h: 1,
            label: label.into(),
            icon: icon.into(),
            icons: vec![],
            icon_on: String::new(),
            color: color.into(),
            kind: Kind::Button { tap: vec![step], hold: vec![], alt: vec![] },
        };
        let open = |t: &str| Step::Open { target: t.into(), args: String::new() };
        let keys = |k: &str| Step::Hotkey { keys: k.into() };
        let media = |command| Step::Media { command };

        let home = Page {
            id: "home".into(),
            name: "Início".into(),
            cols: 5,
            rows: 3,
            items: vec![
                button("k-files", 0, 0, "Arquivos", "folder-open", "#f5c542", open("explorer.exe")),
                button("k-notes", 1, 0, "Bloco de notas", "notebook-pen", "#2f8fe5", open("notepad.exe")),
                button("k-calc", 2, 0, "Calculadora", "calculator", "#7a5bd6", open("calc.exe")),
                Item {
                    id: "k-windows".into(),
                    x: 3,
                    y: 0,
                    w: 1,
                    h: 1,
                    label: "Janelas".into(),
                    icon: "app-window".into(),
                    icons: vec![],
                    icon_on: String::new(),
                    color: "#3aa878".into(),
                    kind: Kind::Folder { page: "windows".into() },
                },
                Item {
                    id: "k-volume".into(),
                    x: 4,
                    y: 0,
                    w: 1,
                    h: 3,
                    label: "Volume".into(),
                    icon: "volume-2".into(),
                    icons: vec![],
                    icon_on: String::new(),
                    color: "#2a45f0".into(),
                    kind: Kind::Slider { target: Level::MasterVolume },
                },
                button("k-prev", 0, 1, "Anterior", "skip-back", "#e0268c", media(Media::Previous)),
                Item {
                    w: 2,
                    ..button("k-play", 1, 1, "Tocar e pausar", "play", "#e0268c", media(Media::PlayPause))
                },
                button("k-next", 3, 1, "Próxima", "skip-forward", "#e0268c", media(Media::Next)),
                button("k-mute", 0, 2, "Mudo", "volume-x", "#2a45f0", Step::Volume { op: VolumeOp::ToggleMute, app: None }),
                button("k-shot", 1, 2, "Capturar tela", "camera", "#2f8fe5", keys("Win+Shift+S")),
                button("k-copy", 2, 2, "Copiar", "copy", "#17181b", keys("Ctrl+C")),
                button("k-paste", 3, 2, "Colar", "clipboard", "#17181b", keys("Ctrl+V")),
            ],
        };
        let windows = Page {
            id: "windows".into(),
            name: "Janelas".into(),
            cols: 4,
            rows: 2,
            items: vec![
                button("w-desktop", 0, 0, "Área de trabalho", "monitor", "#3aa878", keys("Win+D")),
                button("w-left", 1, 0, "Encaixar à esquerda", "arrow-left", "#3aa878", keys("Win+Left")),
                button("w-right", 2, 0, "Encaixar à direita", "arrow-right", "#3aa878", keys("Win+Right")),
                button("w-tasks", 3, 0, "Visão de tarefas", "layout-grid", "#3aa878", keys("Win+Tab")),
                button("w-manager", 0, 1, "Gerenciador", "activity", "#f5c542", keys("Ctrl+Shift+Esc")),
                button("w-settings", 1, 1, "Configurações", "settings", "#17181b", open("ms-settings:")),
                back_key("w-back".into(), 3, 1),
            ],
        };
        Config {
            version: VERSION,
            active_profile: "main".into(),
            hotkey: "Ctrl+Alt+D".into(),
            deck_pos: None,
            profile_locked: false,
            obs: ObsSettings::default(),
            profiles: vec![Profile { id: "main".into(), name: "Principal".into(), home: "home".into(), apps: vec![], pages: vec![home, windows], dials: default_dials("main"), strip: true }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(change: impl FnOnce(&mut Config)) -> String {
        let mut c = Config::default();
        change(&mut c);
        c.validate().unwrap_err()
    }

    #[test]
    fn configuracao_inicial_e_valida() {
        Config::default().validate().unwrap();
    }

    #[test]
    fn recusa_sobreposicao_e_fora_da_grade() {
        assert!(err(|c| c.profiles[0].pages[0].items[1].x = 0).contains("em cima de"));
        assert!(err(|c| c.profiles[0].pages[0].items[4].h = 4).contains("fora da grade"));
        assert!(err(|c| c.profiles[0].pages[0].items[0].w = 0).contains("fora da grade"));
        assert!(err(|c| c.profiles[0].pages[0].items[0].x = 255).contains("fora da grade"));
    }

    #[test]
    fn recusa_referencias_quebradas_e_ids_repetidos() {
        assert!(err(|c| { c.profiles[0].pages.pop(); }).contains("não existe"));
        assert!(err(|c| c.active_profile = "x".into()).contains("perfil ativo"));
        assert!(err(|c| c.profiles[0].pages[0].items[1].id = "k-files".into()).contains("repetido"));
    }

    #[test]
    fn recusa_cor_e_icone_que_poderiam_injetar_css_ou_caminho() {
        assert!(err(|c| c.profiles[0].pages[0].items[0].color = "red;x:y".into()).contains("cor"));
        assert!(err(|c| c.profiles[0].pages[0].items[0].color = "#ééé".into()).contains("cor"));
        assert!(err(|c| c.profiles[0].pages[0].items[0].icon = "img:../../a".into()).contains("ícone"));
    }

    #[test]
    fn perfil_importado_recebe_ids_novos_e_continua_valido() {
        let mut c = Config::default();
        let copy = c.profiles[0].clone().with_new_ids("imp1");
        c.profiles.push(copy);
        c.validate().unwrap();
    }

    #[test]
    fn riscos_listam_programas_abertos() {
        let risks = Config::default().profiles[0].risks();
        assert!(risks.iter().any(|r| r == "Arquivos: abre explorer.exe"));
    }

    #[test]
    fn configuracao_da_versao_anterior_continua_valida() {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        let root = json.as_object_mut().unwrap();
        root.remove("obs");
        root.remove("profileLocked");
        root["version"] = 1.into();
        root["profiles"][0].as_object_mut().unwrap().remove("apps");
        root["profiles"][0].as_object_mut().unwrap().remove("dials");
        let c: Config = serde_json::from_value(json).unwrap();
        assert_eq!(c.upgrade(), Config::default(), "ganha os knobs e mantém o resto");
    }

    #[test]
    fn migracao_troca_so_o_cinza_de_fabrica() {
        let mut c = Config { version: 1, ..Config::default() };
        let items = &mut c.profiles[0].pages[0].items;
        items[0].color = OLD_COLOR.into();
        items[1].color = "#123456".into();
        items[2].color = OLD_COLOR.into();
        items[2].id = "minha".into();
        let c = c.upgrade();
        assert_eq!(c.item("k-files").unwrap().color, "#f5c542");
        assert_eq!(c.profiles[0].pages[0].items[1].color, "#123456");
        assert!(PALETTE.contains(&c.item("minha").unwrap().color.as_str()));
        assert_eq!(c.validate(), Ok(()));
    }

    #[test]
    fn varios_icones_tem_limite_e_as_imagens_entram_no_pacote() {
        assert!(err(|c| c.profiles[0].pages[0].items[0].icons = vec!["x".into(); 4]).contains("demais"));
        assert!(err(|c| c.profiles[0].pages[0].items[0].icons = vec!["../a".into()]).contains("ícone"));
        let mut c = Config::default();
        c.profiles[0].pages[0].items[0].icons = vec!["play".into(), "img:abc".into()];
        c.profiles[0].pages[0].items[0].icon_on = "img:def".into();
        assert_eq!(c.validate(), Ok(()));
        let images = c.profiles[0].images();
        assert!(images.contains("abc") && images.contains("def"));
        assert!(err(|c| c.profiles[0].pages[0].items[0].icon_on = "../a".into()).contains("ícone"));
    }

    #[test]
    fn saida_da_pagina_conta_voltar_e_caminhos_ate_o_inicio() {
        let mut p = Config::default().profiles.remove(0);
        assert!(p.has_exit("home") && p.has_exit("windows"));
        p.pages[1].items.retain(|i| i.id != "w-back");
        assert!(!p.has_exit("windows"));
        // Uma pasta que só leva a outra página sem saída não conta, nem um ciclo entre elas.
        let link = |page: &str| Kind::Folder { page: page.into() };
        p.pages.push(Page { id: "b".into(), name: "B".into(), cols: 1, rows: 1, items: vec![Item { id: "b1".into(), kind: link("windows"), ..back_key(String::new(), 0, 0) }] });
        p.pages[1].items[0].kind = link("b");
        assert!(!p.has_exit("b") && !p.has_exit("windows"));
        p.pages[1].items[1].kind = link("home");
        assert!(p.has_exit("b"));
    }

    #[test]
    fn versao_2_ganha_voltar_so_onde_falta_e_cabe() {
        let mut c = Config { version: 2, ..Config::default() };
        let p = &mut c.profiles[0];
        p.pages[1].items.retain(|i| i.id != "w-back");
        p.pages.push(Page { id: "cheia".into(), name: "Cheia".into(), cols: 1, rows: 1, items: vec![Item { id: "c1".into(), kind: Kind::Button { tap: vec![], hold: vec![], alt: vec![] }, ..back_key(String::new(), 0, 0) }] });
        let home = p.pages[0].clone();
        let c = c.upgrade();
        assert_eq!(c.validate(), Ok(()));
        let p = &c.profiles[0];
        assert_eq!(p.pages[0], home);
        let back = p.pages[1].items.last().unwrap();
        assert_eq!((back.x, back.y, back.label.as_str()), (2, 1, "Voltar"));
        assert_eq!(p.pages[2].items.len(), 1, "sem espaço, fica como está");
    }

    #[test]
    fn faixa_escondida_guarda_os_knobs() {
        let mut p = Config::default().profiles.remove(0);
        assert_eq!(p.shown_dials().len(), 4);
        p.strip = false;
        assert!(p.shown_dials().is_empty() && p.items().any(|i| i.id == "main-d0"));
    }

    #[test]
    fn faixa_so_aceita_knobs_ate_o_limite() {
        assert!(err(|c| { let d = c.profiles[0].dials[0].clone(); c.profiles[0].dials.push(Item { id: "x".into(), ..d }); }).contains("mais de"));
        assert!(err(|c| c.profiles[0].dials[0].kind = Kind::Folder { page: "home".into() }).contains("não é um knob"));
        assert!(err(|c| c.profiles[0].dials[0].id = "k-files".into()).contains("repetido"));
        assert!(Config::default().item("main-d0").is_some());
    }

    #[test]
    fn recusa_endereco_que_nao_e_da_web_e_avisa_dos_riscos_novos() {
        let set = |c: &mut Config, s: Step| c.profiles[0].pages[0].items[0].kind = Kind::Button { tap: vec![s], hold: vec![], alt: vec![] };
        let web = |url: &str| Step::Web { url: url.into(), method: Method::Get, body: String::new() };
        assert!(err(|c| set(c, web("file:///c:/x"))).contains("http"));
        let mut c = Config::default();
        set(&mut c, Step::System { op: SystemOp::ShutDown });
        assert!(c.profiles[0].risks().contains(&"Arquivos: desliga o PC".to_string()));
        set(&mut c, Step::Web { url: "http://a/b".into(), method: Method::Post, body: "x=1".into() });
        assert!(c.profiles[0].risks().contains(&"Arquivos: envia dados (POST) para o endereço http://a/b: x=1".to_string()));
        set(&mut c, Step::Mic { op: VolumeOp::ToggleMute });
        assert!(c.profiles[0].risks().iter().any(|r| r.starts_with("Arquivos:") && r.contains("microfone")));
        let p = &mut c.profiles[0];
        p.strip = false;
        (p.dials[0].label, p.dials[0].kind) = ("Voz".into(), Kind::Knob { target: Level::Mic });
        (p.dials[1].label, p.dials[1].kind) = ("Jogo".into(), Kind::Knob { target: Level::Obs("Mic".into()) });
        assert!(p.risks().contains(&"Voz: ajusta ou muta o microfone".to_string()));
        assert!(p.risks().contains(&"Jogo: ajusta ou muta uma fonte no OBS Mic".to_string()));
        set(&mut c, Step::Obs { op: ObsOp::VirtualCam, name: String::new() });
        assert!(c.profiles[0].risks().contains(&"Arquivos: liga ou desliga a câmera virtual no OBS".to_string()));
    }

    #[test]
    fn timer_tem_limites_e_perfil_importado_nao_se_ativa_sozinho() {
        let timer = |minutes| err(move |c| c.profiles[0].pages[0].items[0].kind = Kind::Widget { show: Show::Timer, minutes });
        assert!(timer(0).contains("timer") && timer(1441).contains("timer"));
        let mut p = Config::default().profiles.remove(0);
        p.apps = vec!["obs64.exe".into()];
        assert!(p.with_new_ids("imp").apps.is_empty());
    }

    #[test]
    fn formato_das_novidades_no_json() {
        let j = |v: serde_json::Value| v.to_string();
        assert_eq!(j(serde_json::to_value(Level::App("chrome.exe".into())).unwrap()), r#"{"app":"chrome.exe"}"#);
        assert_eq!(j(serde_json::to_value(Step::LockProfile).unwrap()), r#"{"do":"lockProfile"}"#);
        let w = serde_json::to_value(Kind::Widget { show: Show::NowPlaying, minutes: 5 }).unwrap();
        assert_eq!((&w["type"], &w["show"]), (&"widget".into(), &"nowPlaying".into()));
    }

    #[test]
    fn json_usa_os_nomes_que_a_interface_espera() {
        let json = serde_json::to_value(Config::default()).unwrap();
        assert_eq!(json["activeProfile"], "main");
        let mute = &json["profiles"][0]["pages"][0]["items"][8]["kind"];
        assert_eq!(mute["type"], "button");
        assert_eq!(mute["tap"][0]["do"], "volume");
        assert_eq!(mute["tap"][0]["op"], "toggleMute");
    }
}
