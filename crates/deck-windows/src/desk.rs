//! Energia, janelas e mouse.

use crate::{apps, input};
use deck_core::{MouseOp, SystemOp, WindowOp};
use std::os::windows::process::CommandExt;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn refused(e: windows::core::Error) -> String {
    format!("O Windows recusou: {}", e.message())
}

/// O `shutdown.exe` cuida das permissões e avisa os programas abertos.
fn shutdown(args: &[&str]) -> Result<(), String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    std::process::Command::new(format!(r"{root}\System32\shutdown.exe"))
        .args(args)
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map(drop)
        .map_err(|e| format!("O Windows recusou: {e}"))
}

pub fn system(op: SystemOp) -> Result<(), String> {
    const MONITOR_OFF: isize = 2;
    match op {
        SystemOp::Lock => unsafe { LockWorkStation() }.map_err(refused),
        SystemOp::ScreenOff => unsafe {
            let command = WPARAM(SC_MONITORPOWER as usize);
            PostMessageW(Some(HWND_BROADCAST), WM_SYSCOMMAND, command, LPARAM(MONITOR_OFF)).map_err(refused)
        },
        SystemOp::Sleep => {
            unsafe { SetSuspendState(false, false, false) }.then_some(()).ok_or_else(|| "Este PC não aceitou suspender".into())
        }
        SystemOp::SignOut => shutdown(&["/l"]),
        SystemOp::Restart => shutdown(&["/r", "/t", "0"]),
        SystemOp::ShutDown => shutdown(&["/s", "/t", "0"]),
    }
}

fn focus(hwnd: HWND) -> Result<(), String> {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        // O Windows só deixa trazer uma janela à frente quem acabou de enviar uma entrada. Esta tecla não existe.
        let _ = input::nudge();
        SetForegroundWindow(hwnd).as_bool().then_some(()).ok_or_else(|| "O Windows não deixou trazer a janela à frente".into())
    }
}

/// Sem programa, age na janela em uso.
pub fn window(op: WindowOp, app: &str) -> Result<(), String> {
    let windows = if app.is_empty() {
        vec![input::target().ok_or("Nenhuma janela em uso")?]
    } else {
        apps::windows_of(app)
    };
    let first = *windows.first().ok_or_else(|| format!("{app} não está aberto"))?;
    unsafe {
        match op {
            WindowOp::Focus => focus(first)?,
            WindowOp::Close => {
                for w in windows {
                    PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(refused)?;
                }
            }
            WindowOp::Minimize => {
                let _ = ShowWindowAsync(first, SW_MINIMIZE);
            }
            WindowOp::Maximize => {
                let _ = ShowWindowAsync(first, if IsZoomed(first).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
            }
            WindowOp::Pin => {
                let pinned = GetWindowLongPtrW(first, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
                let place = if pinned { HWND_NOTOPMOST } else { HWND_TOPMOST };
                SetWindowPos(first, Some(place), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).map_err(refused)?;
            }
        }
    }
    Ok(())
}

pub fn mouse(op: MouseOp) -> Result<(), String> {
    let event = |flags, data: i32| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, mouseData: data as u32, ..Default::default() } },
    };
    let left = [event(MOUSEEVENTF_LEFTDOWN, 0), event(MOUSEEVENTF_LEFTUP, 0)];
    let step = 3 * WHEEL_DELTA as i32;
    match op {
        MouseOp::Left => input::send(&left),
        MouseOp::Double => input::send(&[left, left].concat()),
        MouseOp::Right => input::send(&[event(MOUSEEVENTF_RIGHTDOWN, 0), event(MOUSEEVENTF_RIGHTUP, 0)]),
        MouseOp::Middle => input::send(&[event(MOUSEEVENTF_MIDDLEDOWN, 0), event(MOUSEEVENTF_MIDDLEUP, 0)]),
        MouseOp::ScrollUp => input::send(&[event(MOUSEEVENTF_WHEEL, step)]),
        MouseOp::ScrollDown => input::send(&[event(MOUSEEVENTF_WHEEL, -step)]),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn programa_fechado_vira_erro_legivel() {
        let e = super::window(deck_core::WindowOp::Close, "nao-existe-mesmo.exe").unwrap_err();
        assert_eq!(e, "nao-existe-mesmo.exe não está aberto");
    }
}
