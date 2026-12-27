use deck_core::Media;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow};

/// Último programa em foco que não era o nosso.
static TARGET: AtomicIsize = AtomicIsize::new(0);

fn is_ours(hwnd: HWND) -> bool {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid == GetCurrentProcessId()
    }
}

/// Guarda o programa em foco, para devolver o foco a ele antes de enviar teclas.
pub fn remember_target() {
    let hwnd = unsafe { GetForegroundWindow() };
    if !hwnd.is_invalid() && !is_ours(hwnd) {
        TARGET.store(hwnd.0 as isize, Ordering::Relaxed);
    }
}

/// Janela em que o usuário está trabalhando.
pub fn target() -> Option<HWND> {
    let current = unsafe { GetForegroundWindow() };
    if !current.is_invalid() && !is_ours(current) {
        return Some(current);
    }
    let last = HWND(TARGET.load(Ordering::Relaxed) as *mut _);
    (!last.is_invalid() && unsafe { IsWindow(Some(last)) }.as_bool()).then_some(last)
}

fn focus_target() {
    let current = unsafe { GetForegroundWindow() };
    if current.is_invalid() || !is_ours(current) {
        return;
    }
    let target = HWND(TARGET.load(Ordering::Relaxed) as *mut _);
    unsafe {
        if target.is_invalid() || !IsWindow(Some(target)).as_bool() || !SetForegroundWindow(target).as_bool() {
            return;
        }
        for _ in 0..20 {
            if GetForegroundWindow() == target {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn named_key(name: &str) -> Option<VIRTUAL_KEY> {
    Some(match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => VK_CONTROL,
        "shift" => VK_SHIFT,
        "alt" => VK_MENU,
        "win" | "meta" | "super" => VK_LWIN,
        "enter" => VK_RETURN,
        "esc" | "escape" => VK_ESCAPE,
        "tab" => VK_TAB,
        "space" => VK_SPACE,
        "backspace" => VK_BACK,
        "delete" | "del" => VK_DELETE,
        "insert" => VK_INSERT,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" => VK_PRIOR,
        "pagedown" => VK_NEXT,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "printscreen" => VK_SNAPSHOT,
        "pause" => VK_PAUSE,
        "capslock" => VK_CAPITAL,
        "numlock" => VK_NUMLOCK,
        "scrolllock" => VK_SCROLL,
        "menu" => VK_APPS,
        "num+" => VK_ADD,
        "num-" => VK_SUBTRACT,
        "num*" => VK_MULTIPLY,
        "num/" => VK_DIVIDE,
        other => {
            let number = |prefix: &str| other.strip_prefix(prefix).and_then(|n| n.parse::<u16>().ok());
            if let Some(n @ 1..=24) = number("f") {
                VIRTUAL_KEY(VK_F1.0 + n - 1)
            } else if let Some(n @ 0..=9) = number("num") {
                VIRTUAL_KEY(VK_NUMPAD0.0 + n)
            } else {
                return None;
            }
        }
    })
}

/// Lê um atalho como `Ctrl+Shift+S`. Os modificadores saem primeiro.
pub fn parse_hotkey(keys: &str) -> Result<Vec<u16>, String> {
    let keys = keys.trim();
    // "Ctrl++" e "Ctrl+Num+" terminam na própria tecla "+".
    let (head, plus_key) = match keys.strip_suffix('+') {
        Some(rest) if rest.is_empty() || rest.ends_with('+') => (rest.trim_end_matches('+'), Some("+")),
        Some(rest) if rest.to_ascii_lowercase().ends_with("num") => (rest[..rest.len() - 3].trim_end_matches('+'), Some("num+")),
        _ => (keys, None),
    };
    let parts = head.split('+').map(str::trim).filter(|p| plus_key.is_none() || !p.is_empty()).chain(plus_key);

    let (mut mods, mut main) = (Vec::new(), Vec::new());
    for part in parts {
        if part.is_empty() {
            return Err(format!("Atalho incompleto: \"{keys}\""));
        }
        let vk = match named_key(part) {
            Some(vk) => vk.0,
            None => {
                let mut units = part.encode_utf16();
                let (Some(unit), None) = (units.next(), units.next()) else {
                    return Err(format!("Tecla desconhecida: \"{part}\""));
                };
                let lower = char::from_u32(unit as u32).map_or(unit, |c| c.to_lowercase().next().map_or(unit, |c| c as u16));
                let scan = unsafe { VkKeyScanW(lower) };
                if scan == -1 {
                    return Err(format!("A tecla \"{part}\" não existe no teclado atual"));
                }
                // O byte alto diz quais modificadores o caractere exige neste layout.
                for (bit, vk) in [(1, VK_SHIFT), (2, VK_CONTROL), (4, VK_MENU)] {
                    if (scan >> 8) & bit != 0 && !mods.contains(&vk.0) {
                        mods.push(vk.0);
                    }
                }
                (scan & 0xff) as u16
            }
        };
        let is_mod = [VK_CONTROL.0, VK_SHIFT.0, VK_MENU.0, VK_LWIN.0].contains(&vk);
        let list = if is_mod { &mut mods } else { &mut main };
        if !list.contains(&vk) {
            list.push(vk);
        }
    }
    if main.len() > 1 {
        return Err(format!("Use só uma tecla além de Ctrl, Shift, Alt e Win: \"{keys}\""));
    }
    mods.extend(main);
    Ok(mods)
}

fn key(vk: u16, up: bool) -> INPUT {
    let extended = [
        VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_INSERT, VK_DELETE, VK_LWIN, VK_APPS,
        VK_DIVIDE, VK_NUMLOCK, VK_SNAPSHOT, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
    ]
    .iter()
    .any(|k| k.0 == vk);
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    raw(VIRTUAL_KEY(vk), scan, flags)
}

fn raw(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

pub fn send(inputs: &[INPUT]) -> Result<(), String> {
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("O Windows bloqueou o envio de teclas".into())
    }
}

/// Solta uma tecla que não existe em nenhum teclado, só para contar como entrada do usuário.
pub fn nudge() -> Result<(), String> {
    send(&[key(0xE8, true)])
}

pub fn hotkey(keys: &str) -> Result<(), String> {
    let vks = parse_hotkey(keys)?;
    focus_target();
    let inputs: Vec<INPUT> = vks.iter().map(|&k| key(k, false)).chain(vks.iter().rev().map(|&k| key(k, true))).collect();
    send(&inputs)
}

pub fn text(text: &str) -> Result<(), String> {
    focus_target();
    let mut inputs = Vec::with_capacity(text.len() * 2);
    for unit in text.replace("\r\n", "\n").encode_utf16() {
        match unit {
            0x0a => inputs.extend([key(VK_RETURN.0, false), key(VK_RETURN.0, true)]),
            0x09 => inputs.extend([key(VK_TAB.0, false), key(VK_TAB.0, true)]),
            _ => inputs.extend([
                raw(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE),
                raw(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ]),
        }
    }
    send(&inputs)
}

pub fn media(command: Media) -> Result<(), String> {
    let vk = match command {
        Media::PlayPause => VK_MEDIA_PLAY_PAUSE,
        Media::Next => VK_MEDIA_NEXT_TRACK,
        Media::Previous => VK_MEDIA_PREV_TRACK,
        Media::Stop => VK_MEDIA_STOP,
    };
    send(&[key(vk.0, false), key(vk.0, true)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_atalhos_com_modificadores_primeiro() {
        assert_eq!(parse_hotkey("Ctrl+Shift+S").unwrap(), [0x11, 0x10, 0x53]);
        assert_eq!(parse_hotkey("s + ctrl").unwrap(), [0x11, 0x53]);
        assert_eq!(parse_hotkey("Win+Left").unwrap(), [0x5b, 0x25]);
        assert_eq!(parse_hotkey("F13").unwrap(), [0x7c]);
        assert_eq!(parse_hotkey("Ctrl+Num5").unwrap(), [0x11, 0x65]);
    }

    #[test]
    fn aceita_a_tecla_mais() {
        assert_eq!(parse_hotkey("Ctrl+Num+").unwrap(), [0x11, 0x6b]);
        assert!(parse_hotkey("Ctrl++").unwrap().len() >= 2);
    }

    #[test]
    fn recusa_atalhos_invalidos() {
        for bad in ["", "Ctrl+", "Ctrl+Banana", "A+B", "Ctrl+A+"] {
            assert!(parse_hotkey(bad).is_err(), "{bad} deveria falhar");
        }
    }
}
