//! Liga o servidor de aparelhos ao app e oferece os comandos de pareamento ao editor.

use crate::commands::App;
use deck_core::{Config, Event};
use deck_server::{DeviceInfo, Host, Server, INVITE_TTL};
use serde::Serialize;
use std::net::Ipv4Addr;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

/// Separa os aparelhos das janelas na origem de cada toque.
const PREFIX: &str = "device:";

/// O erro pode citar o caminho de um arquivo ou programa. O aparelho só fica sabendo que falhou.
pub fn public(event: Event) -> Event {
    match event {
        Event::Failed { item, .. } => Event::Failed { item, error: "Falhou. Teste a tecla no editor do PC para ver o motivo".into() },
        other => other,
    }
}

pub fn device_of(surface: &str) -> Option<&str> {
    surface.strip_prefix(PREFIX)
}

struct AppHost(AppHandle);

impl AppHost {
    fn app(&self) -> State<'_, App> {
        self.0.state()
    }

    /// Um aparelho só alcança o perfil que está vendo.
    fn check_active(&self, id: &str) -> Result<(), String> {
        let c = self.app().snapshot();
        let active = c.profiles.iter().find(|p| p.id == c.active_profile);
        let found = active.is_some_and(|p| p.items().any(|i| i.id == id));
        found.then_some(()).ok_or_else(|| "Esta tecla não existe mais".into())
    }
}

impl Host for AppHost {
    fn config(&self) -> Config {
        self.app().snapshot()
    }
    fn watch(&self, device: &str, page: Option<&str>) {
        self.app().live.watch(&format!("{PREFIX}{device}"), page);
    }
    fn press(&self, device: &str, item: &str, hold: bool) -> Result<(), String> {
        self.check_active(item)?;
        self.app().press(&format!("{PREFIX}{device}"), item, hold)
    }
    fn set_level(&self, item: &str, value: f32) -> Result<(), String> {
        self.check_active(item)?;
        self.app().set_level(item, value)
    }
    fn image(&self, hash: &str) -> Option<Vec<u8>> {
        self.app().image(hash)
    }
    fn changed(&self) {
        let _ = self.0.emit("devices", ());
    }
}

pub fn start(app: &AppHandle) -> Result<(), String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    let rt = tauri::async_runtime::handle().inner().clone();
    let server = Server::open(&dir, Ipv4Addr::UNSPECIFIED, rt, Arc::new(AppHost(app.clone())))?;
    let _ = app.state::<App>().server.set(server);
    Ok(())
}

pub fn send(app: &AppHandle, device: Option<&str>, kind: &str, body: &impl Serialize) {
    let Some(state) = app.try_state::<App>() else { return };
    if let (Some(server), Ok(body)) = (state.server.get(), serde_json::to_value(body)) {
        server.send(device, kind, body);
    }
}

fn server<'a>(app: &'a State<'_, App>) -> Result<&'a Server, String> {
    app.server.get().ok_or_else(|| "A conexão com aparelhos não iniciou. Reinicie o app.".into())
}

#[derive(Serialize)]
pub struct DeviceList {
    devices: Vec<DeviceInfo>,
    inviting: bool,
}

#[tauri::command]
pub async fn list_devices(app: State<'_, App>) -> Result<DeviceList, String> {
    let s = server(&app)?;
    Ok(DeviceList { devices: s.devices(), inviting: s.inviting() })
}

#[derive(Serialize)]
pub struct Invite {
    text: String,
    svg: String,
    seconds: u64,
}

#[tauri::command]
pub async fn invite_device(app: State<'_, App>) -> Result<Invite, String> {
    let text = server(&app)?.invite(INVITE_TTL)?;
    let svg = qrcode::QrCode::new(&text)
        .map_err(|e| e.to_string())?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(260, 260)
        .build();
    Ok(Invite { text, svg, seconds: INVITE_TTL.as_secs() })
}

#[tauri::command]
pub async fn cancel_invite(app: State<'_, App>) -> Result<(), String> {
    server(&app)?.cancel_invite();
    Ok(())
}

#[tauri::command]
pub async fn revoke_device(app: State<'_, App>, id: String) -> Result<(), String> {
    server(&app)?.revoke(&id)
}
