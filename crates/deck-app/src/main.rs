#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod live;
mod remote;
mod update;
mod windows;

use commands::{App, Exec, InnerState};
use deck_core::{Engine, Event, Nav, Sink, Store};
use deck_obs::Obs;
use deck_windows::{Audio, Brightness, Windows};
use live::Live;
use std::sync::mpsc::channel;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;

/// Inicia só na bandeja, sem abrir o editor.
const TRAY_ONLY: &str = "--bandeja";

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let store = Store::new(app.path().app_config_dir()?);
    let loaded = store.load();

    let (wake, woken) = channel();
    let (on_audio, on_light, on_obs, editor) = (wake.clone(), wake.clone(), wake.clone(), handle.clone());
    let exec = Arc::new(Exec {
        windows: Windows {
            audio: Audio::start(move || _ = on_audio.send(())),
            brightness: Brightness::start(move || _ = on_light.send(())),
            sounds: Default::default(),
        },
        obs: Obs::start(tauri::async_runtime::handle().inner(), move || {
            let _ = on_obs.send(());
            let _ = editor.emit_to(windows::EDITOR, "obs", ());
        }),
    });

    let on_event = handle.clone();
    let sink: Sink = Arc::new(move |surface, event| match event {
        Event::Nav { nav: Nav::Profile { profile } } => {
            if let Err(error) = commands::activate_profile(&on_event, &profile, true) {
                eprintln!("Falha ao trocar de perfil: {error}");
            }
        }
        Event::Nav { nav: Nav::Lock } => windows::report(commands::toggle_lock(&on_event)),
        Event::Nav { nav } => match remote::device_of(surface) {
            Some(device) => remote::send(&on_event, Some(device), "nav", &nav),
            None => drop(on_event.emit_to(surface, "nav", nav)),
        },
        event => {
            match &event {
                Event::Failed { item, .. } => on_event.state::<commands::App>().live.settle(item, true),
                Event::Done { item } | Event::Cancelled { item } => on_event.state::<commands::App>().live.settle(item, false),
                _ => {}
            }
            match remote::device_of(surface) {
                Some(device) => remote::send(&on_event, Some(device), "action", &remote::public(event)),
                None => drop(on_event.emit_to(surface, "action", event)),
            }
        }
    });

    let hotkey = loaded.config.hotkey.clone();
    let mut notice = loaded.notice;
    app.manage(App::new(InnerState {
        engine: Engine::new(exec.clone(), sink),
        exec,
        live: Live::new(wake, store.dir().join("contadores.json")),
        store,
        config: loaded.config,
    }));
    app.state::<App>().apply_obs();
    let on_wake = handle.clone();
    std::thread::Builder::new()
        .name("ao-vivo".into())
        .stack_size(512 * 1024)
        .spawn(move || live::run(on_wake, woken))?;
    live::watch_focus(&handle);
    if let Err(e) = windows::register_hotkey(&handle, None, &hotkey) {
        notice.get_or_insert_with(String::new).push_str(&format!(" {e}"));
    }
    if let Err(e) = remote::start(&handle) {
        notice.get_or_insert_with(String::new).push_str(&format!(" Aparelhos não vão conectar: {e}"));
    }
    app.state::<App>().set_notice(notice.map(|n| n.trim().to_string()));

    build_tray(&handle)?;
    if !std::env::args().any(|a| a == TRAY_ONLY) {
        windows::open_editor(&handle)?;
    }
    update::start(&handle);
    Ok(())
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "deck", "Mostrar ou esconder o deck", true, None::<&str>)?,
            &MenuItem::with_id(app, "editor", "Abrir o editor", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip("Stream Deck Virtual")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "deck" => windows::toggle_deck(app),
            "editor" => windows::report(windows::open_editor(app)),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                windows::toggle_deck(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| windows::report(windows::open_editor(app))))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Updates::default())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, e| {
                    if e.state() == ShortcutState::Pressed {
                        windows::toggle_deck(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_config,
            commands::press,
            commands::set_level,
            commands::watch,
            commands::obs_info,
            commands::set_obs,
            commands::programs,
            commands::pick_target,
            commands::installed_apps,
            commands::sound_devices,
            commands::app_icon,
            commands::store_image,
            commands::get_image,
            commands::export_profile,
            commands::preview_import,
            commands::confirm_import,
            commands::fit_deck,
            commands::show_deck,
            commands::hide_deck,
            commands::open_editor,
            remote::list_devices,
            remote::invite_device,
            remote::cancel_invite,
            remote::revoke_device,
            update::update_info,
            update::check_update,
            update::install_update,
        ])
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("falha ao iniciar o app")
        .run(|app, event| match event {
            // Sem janelas abertas o app continua na bandeja. `code` só existe quando o usuário escolhe Sair.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            RunEvent::WindowEvent { label, event: WindowEvent::Destroyed, .. } => app.state::<App>().live.watch(&label, None),
            _ => {}
        });
}
