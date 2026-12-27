//! Janelas do editor e do deck flutuante. Nenhuma delas existe enquanto não está em uso.

use crate::commands::App;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

pub const DECK: &str = "deck";
pub const EDITOR: &str = "editor";
/// Tempo que o deck escondido continua na memória, para reabrir na hora.
const KEEP_WARM: Duration = Duration::from_secs(60);

/// Os três primeiros são o padrão do Tauri. O último evita um processo de página de reserva (cerca de 35 MB).
/// As duas janelas precisam usar os mesmos argumentos, porque dividem o mesmo navegador.
const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,SpareRendererForSitePerProcess";

/// Muda a cada vez que o deck aparece ou some, para um temporizador antigo não destruir um deck em uso.
static DECK_USE: AtomicU64 = AtomicU64::new(0);

pub fn report<T, E: std::fmt::Display>(r: Result<T, E>) {
    if let Err(e) = r {
        eprintln!("Falha em uma janela: {e}");
    }
}

pub fn open_editor(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window(EDITOR) {
        w.unminimize()?;
        w.show()?;
        return w.set_focus();
    }
    WebviewWindowBuilder::new(app, EDITOR, WebviewUrl::App("index.html?view=editor".into()))
        .title("Stream Deck Virtual")
        .inner_size(1320.0, 840.0)
        .min_inner_size(980.0, 620.0)
        .center()
        .decorations(false)
        .additional_browser_args(BROWSER_ARGS)
        .background_color(tauri::window::Color(0x16, 0x16, 0x17, 0xff))
        .build()?;
    Ok(())
}

pub fn show_deck(app: &AppHandle) -> tauri::Result<()> {
    deck_windows::remember_target();
    DECK_USE.fetch_add(1, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window(DECK) {
        w.show()?;
        return w.emit("shown", ()); // A página volta a pedir o estado das teclas.
    }
    // Nasce invisível: a interface chama `fit_deck` quando está pronta, sem piscar em branco.
    WebviewWindowBuilder::new(app, DECK, WebviewUrl::App("index.html?view=deck".into()))
        .title("Deck")
        .visible(false)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .focusable(false)
        .additional_browser_args(BROWSER_ARGS)
        .background_color(tauri::window::Color(0x16, 0x16, 0x17, 0xff))
        .build()?;
    Ok(())
}

pub fn hide_deck(app: &AppHandle) -> tauri::Result<()> {
    let Some(w) = app.get_webview_window(DECK) else { return Ok(()) };
    if let Ok(p) = w.outer_position() {
        app.state::<App>().save_deck_pos((p.x, p.y));
    }
    w.hide()?;
    app.state::<App>().live.watch(DECK, None);
    let ticket = DECK_USE.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(KEEP_WARM);
        if DECK_USE.load(Ordering::Relaxed) == ticket {
            if let Some(w) = app.get_webview_window(DECK) {
                report(w.destroy());
            }
        }
    });
    Ok(())
}

pub fn toggle_deck(app: &AppHandle) {
    let visible = app.get_webview_window(DECK).is_some_and(|w| w.is_visible().unwrap_or(false));
    report(if visible { hide_deck(app) } else { show_deck(app) });
}

/// Ajusta o tamanho do deck e, na primeira vez, posiciona e mostra.
pub fn fit_deck(w: &WebviewWindow, width: f64, height: f64) -> tauri::Result<()> {
    w.set_size(LogicalSize::new(width.clamp(120.0, 1600.0), height.clamp(120.0, 1200.0)))?;
    if w.is_visible()? {
        return Ok(());
    }
    let saved = w.state::<App>().deck_pos().filter(|&(x, y)| {
        w.available_monitors().unwrap_or_default().iter().any(|m| {
            let (p, s) = (m.position(), m.size());
            x >= p.x - 50 && y >= p.y - 10 && x < p.x + s.width as i32 - 80 && y < p.y + s.height as i32 - 80
        })
    });
    let pos = match (saved, w.primary_monitor()?) {
        (Some((x, y)), _) => Some(PhysicalPosition::new(x, y)),
        (None, Some(m)) => {
            let (p, s, k) = (m.position(), m.size(), m.scale_factor());
            let edge = |total: u32, size: f64, margin: f64| total as i32 - ((size + margin) * k) as i32;
            Some(PhysicalPosition::new(p.x + edge(s.width, width, 24.0), p.y + edge(s.height, height, 72.0)))
        }
        _ => None,
    };
    if let Some(p) = pos {
        w.set_position(p)?;
    }
    w.show()
}

/// Registra o novo atalho antes de soltar o antigo, para nunca ficar sem nenhum.
pub fn register_hotkey(app: &AppHandle, old: Option<&str>, new: &str) -> Result<(), String> {
    let shortcut: Shortcut = new.parse().map_err(|_| format!("Atalho inválido para o deck: {new}"))?;
    app.global_shortcut()
        .register(shortcut)
        .map_err(|_| format!("O atalho {new} já está em uso por outro programa. Escolha outro no editor."))?;
    if let Some(Ok(old)) = old.map(str::parse::<Shortcut>) {
        let _ = app.global_shortcut().unregister(old);
    }
    Ok(())
}
