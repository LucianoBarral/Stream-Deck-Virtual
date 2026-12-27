//! Programas abertos: qual está em foco e o volume de cada um.
//! Um programa é identificado pelo nome do executável em minúsculas, como `chrome.exe`.

use crate::audio::{shift, LevelState};
use deck_core::VolumeOp;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use windows::core::{implement, Interface, Result as WinResult, BOOL, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn exe_name(pid: u32) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        result.ok()?;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    Some(path.rsplit('\\').next()?.to_lowercase())
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn window_exe(hwnd: HWND) -> Option<String> {
    let pid = window_pid(hwnd);
    let name = exe_name(pid)?;
    if name != "applicationframehost.exe" {
        return Some(name);
    }
    // Apps da loja vivem dentro de uma moldura do Windows. O programa real é dono de uma janela filha.
    unsafe extern "system" fn child(hwnd: HWND, found: LPARAM) -> BOOL {
        let found = &mut *(found.0 as *mut (u32, u32));
        let pid = window_pid(hwnd);
        if pid != found.0 {
            found.1 = pid;
        }
        (found.1 == 0).into()
    }
    let mut found = (pid, 0u32);
    let _ = unsafe { EnumChildWindows(Some(hwnd), Some(child), LPARAM(&mut found as *mut _ as isize)) };
    exe_name(found.1)
}

/// Programas com janela visível, para escolher no editor.
pub fn window_apps() -> Vec<String> {
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        let out = &mut *(out.0 as *mut BTreeSet<String>);
        if IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 && window_pid(hwnd) != std::process::id() {
            out.extend(window_exe(hwnd));
        }
        true.into()
    }
    let mut out = BTreeSet::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize)) };
    out.into_iter().collect()
}

/// Janelas visíveis de um programa, da mais recente para a mais antiga.
pub fn windows_of(app: &str) -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 {
            (*(out.0 as *mut Vec<HWND>)).push(hwnd);
        }
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all.retain(|w| window_exe(*w).is_some_and(|e| e.eq_ignore_ascii_case(app)));
    all
}

static FOCUS: OnceLock<Sender<String>> = OnceLock::new();

/// Avisa quando outro programa recebe o foco. O Windows chama, nada fica consultando.
/// Só a primeira chamada tem efeito.
pub fn watch_focus(on_focus: impl Fn(&str) + Send + 'static) {
    let (tx, rx) = channel::<String>();
    if FOCUS.set(tx).is_err() {
        return;
    }
    unsafe extern "system" fn changed(_: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
        if let (Some(tx), Some(exe)) = (FOCUS.get(), window_exe(hwnd)) {
            let _ = tx.send(exe);
        }
    }
    let small = || std::thread::Builder::new().stack_size(256 * 1024);
    let _ = small().name("foco".into()).spawn(|| unsafe {
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let mut msg = MSG::default();
        while !hook.is_invalid() && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    });
    let _ = small().name("foco-aviso".into()).spawn(move || {
        while let Ok(mut exe) = rx.recv() {
            // Alt+Tab passa por janelas do Windows no caminho: vale só onde o foco parou.
            while let Ok(next) = rx.recv_timeout(Duration::from_millis(250)) {
                exe = next;
            }
            on_focus(&exe);
        }
    });
}

/// `true` quando a lista de programas mudou, `false` quando só um volume mudou.
pub type OnMix = Arc<dyn Fn(bool) + Send + Sync>;

struct Session {
    app: String,
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
    events: IAudioSessionEvents,
}

/// Programas com som na saída padrão. Avisa mudanças enquanto existir.
pub struct Mixer {
    manager: IAudioSessionManager2,
    created: IAudioSessionNotification,
    sessions: Vec<Session>,
}

impl Mixer {
    pub fn open(enumerator: &IMMDeviceEnumerator, on_mix: &OnMix) -> WinResult<Self> {
        unsafe {
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let created: IAudioSessionNotification = NewSession(on_mix.clone()).into();
            manager.RegisterSessionNotification(&created)?;
            let mut mixer = Mixer { manager, created, sessions: Vec::new() };
            let list = mixer.manager.GetSessionEnumerator()?;
            for i in 0..list.GetCount()? {
                let control: IAudioSessionControl2 = list.GetSession(i)?.cast()?;
                if control.GetState()? == AudioSessionStateExpired {
                    continue;
                }
                let Some(app) = exe_name(control.GetProcessId().unwrap_or(0)) else { continue };
                let volume = control.cast()?;
                let events: IAudioSessionEvents = SessionWatcher(on_mix.clone()).into();
                control.RegisterAudioSessionNotification(&events)?;
                mixer.sessions.push(Session { app, control, volume, events });
            }
            Ok(mixer)
        }
    }

    /// Um programa pode ter várias sessões. Vale a mais alta, e o mudo só quando todas estão mudas.
    pub fn levels(&self) -> BTreeMap<String, LevelState> {
        let mut out = BTreeMap::new();
        for s in &self.sessions {
            let (Ok(value), Ok(muted)) = (unsafe { s.volume.GetMasterVolume() }, unsafe { s.volume.GetMute() }) else {
                continue;
            };
            let e = out.entry(s.app.clone()).or_insert(LevelState { value, muted: muted.as_bool() });
            e.value = e.value.max(value);
            e.muted &= muted.as_bool();
        }
        out
    }

    fn each(&self, app: &str, f: impl Fn(&ISimpleAudioVolume) -> WinResult<()>) -> Result<(), String> {
        let mut found = false;
        for s in self.sessions.iter().filter(|s| s.app.eq_ignore_ascii_case(app)) {
            f(&s.volume).map_err(|e| format!("O Windows recusou a mudança de volume: {}", e.message()))?;
            found = true;
        }
        found.then_some(()).ok_or_else(|| format!("{app} não está tocando nenhum som"))
    }

    pub fn set(&self, app: &str, value: f32) -> Result<(), String> {
        self.each(app, |v| unsafe {
            v.SetMasterVolume(value, std::ptr::null())?;
            if value > 0.0 {
                v.SetMute(false, std::ptr::null())?;
            }
            Ok(())
        })
    }

    pub fn apply(&self, app: &str, op: VolumeOp) -> Result<(), String> {
        let level = self.levels().get(&app.to_lowercase()).copied();
        match op {
            VolumeOp::ToggleMute => {
                let muted = !level.is_some_and(|l| l.muted);
                self.each(app, |v| unsafe { v.SetMute(muted, std::ptr::null()) })
            }
            _ => self.set(app, shift(level.map_or(0.0, |l| l.value), op)),
        }
    }
}

impl Drop for Mixer {
    fn drop(&mut self) {
        unsafe {
            for s in &self.sessions {
                let _ = s.control.UnregisterAudioSessionNotification(&s.events);
            }
            let _ = self.manager.UnregisterSessionNotification(&self.created);
        }
    }
}

#[implement(IAudioSessionNotification)]
struct NewSession(OnMix);

impl IAudioSessionNotification_Impl for NewSession_Impl {
    fn OnSessionCreated(&self, _: windows::core::Ref<'_, IAudioSessionControl>) -> WinResult<()> {
        (self.0)(true);
        Ok(())
    }
}

#[implement(IAudioSessionEvents)]
struct SessionWatcher(OnMix);

impl IAudioSessionEvents_Impl for SessionWatcher_Impl {
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> WinResult<()> {
        (self.0)(false);
        Ok(())
    }
    fn OnStateChanged(&self, state: AudioSessionState) -> WinResult<()> {
        if state == AudioSessionStateExpired {
            (self.0)(true);
        }
        Ok(())
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> WinResult<()> {
        (self.0)(true);
        Ok(())
    }
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> WinResult<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> WinResult<()> {
        Ok(())
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> WinResult<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> WinResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reconhece_o_proprio_executavel() {
        let name = super::exe_name(std::process::id()).unwrap();
        assert!(name.starts_with("deck_windows") && name.ends_with(".exe"), "{name}");
        assert_eq!(super::exe_name(0), None);
    }
}
