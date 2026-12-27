//! Atualização automática pelas versões publicadas no GitHub.
//! O pacote só é aceito com a assinatura do projeto, conferida pelo plugin antes de instalar.

use crate::commands::App;
use serde::Serialize;
use std::time::Duration;
use tauri::async_runtime::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Sem internet, tenta de novo antes.
const RETRY: Duration = Duration::from_secs(15 * 60);
/// Com o pacote pronto, espera um momento em que ninguém está usando o deck.
const LOOK: Duration = Duration::from_secs(60);

/// Versão já baixada, à espera da hora de instalar.
#[derive(Default)]
pub struct Updates(Mutex<Option<(Update, Vec<u8>)>>);

#[derive(Clone, Serialize)]
pub struct Info {
    version: String,
    ready: Option<String>,
    /// Só a cópia instalada se atualiza. A de desenvolvimento fica como está.
    installed: bool,
}

fn installed() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.with_file_name("uninstall.exe").exists())
}

fn info(app: &AppHandle) -> Info {
    let ready = app.state::<Updates>().0.try_lock().ok().and_then(|r| r.as_ref().map(|(u, _)| u.version.clone()));
    Info { version: app.package_info().version.to_string(), ready, installed: installed() }
}

/// Procura e baixa. Se já há uma versão baixada, só troca por outra mais nova.
async fn fetch(app: &AppHandle) -> Result<(), String> {
    let fail = |e: tauri_plugin_updater::Error| format!("Não foi possível procurar atualizações: {e}");
    let updates = app.state::<Updates>();
    let mut ready = updates.0.lock().await;
    // O argumento vai para o app que reabre: ele volta direto para a bandeja.
    let updater = app.updater_builder().installer_arg(crate::TRAY_ONLY).build().map_err(fail)?;
    let Some(update) = updater.check().await.map_err(fail)? else { return Ok(()) };
    if ready.as_ref().is_some_and(|(u, _)| u.version == update.version) {
        return Ok(());
    }
    let bytes = update.download(|_, _| {}, || {}).await.map_err(fail)?;
    *ready = Some((update, bytes));
    drop(ready);
    let _ = app.emit("update", info(app));
    Ok(())
}

/// Instala em silêncio e reabre o app. Quando dá certo, este processo termina aqui.
async fn install(app: &AppHandle) -> Result<(), String> {
    let updates = app.state::<Updates>();
    let ready = updates.0.lock().await;
    let (update, bytes) = ready.as_ref().ok_or("Nenhuma atualização pronta")?;
    update.install(bytes).map_err(|e| format!("Não foi possível instalar a atualização: {e}"))
}

pub fn start(app: &AppHandle) {
    if !installed() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        let wait = match tauri::async_runtime::block_on(fetch(&app)) {
            Ok(()) => EVERY,
            Err(e) => {
                eprintln!("{e}");
                RETRY
            }
        };
        let mut waited = Duration::ZERO;
        while waited < wait {
            let step = if info(&app).ready.is_some() { LOOK } else { wait };
            if step == LOOK && app.webview_windows().is_empty() && app.state::<App>().live.resting() {
                if let Err(e) = tauri::async_runtime::block_on(install(&app)) {
                    eprintln!("{e}");
                    std::thread::sleep(RETRY);
                    break;
                }
            }
            std::thread::sleep(step);
            waited += step;
        }
    });
}

#[tauri::command]
pub async fn update_info(app: AppHandle) -> Result<Info, String> {
    Ok(info(&app))
}

#[tauri::command]
pub async fn check_update(app: AppHandle, _state: State<'_, Updates>) -> Result<Info, String> {
    if installed() {
        fetch(&app).await?;
    }
    Ok(info(&app))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    install(&app).await
}
