//! Volume geral. Uma thread dona dos objetos COM dorme até chegar um pedido ou um aviso do Windows.

use crate::apps::{Mixer, OnMix};
use deck_core::VolumeOp;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use windows::core::{implement, interface, IUnknown, IUnknown_Vtbl, Result as WinResult, GUID, HRESULT, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LevelState {
    pub value: f32,
    pub muted: bool,
}

/// De quem é o volume.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Master,
    Mic,
    /// Nome do executável.
    App(String),
}

/// Saída ou entrada de áudio ligada agora.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub input: bool,
    /// É a padrão do Windows.
    pub active: bool,
}

/// O Windows não tem uma API pública para trocar a saída padrão. Esta é a que o painel de som dele usa.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn _0(&self) -> HRESULT;
    unsafe fn _1(&self) -> HRESULT;
    unsafe fn _2(&self) -> HRESULT;
    unsafe fn _3(&self) -> HRESULT;
    unsafe fn _4(&self) -> HRESULT;
    unsafe fn _5(&self) -> HRESULT;
    unsafe fn _6(&self) -> HRESULT;
    unsafe fn _7(&self) -> HRESULT;
    unsafe fn _8(&self) -> HRESULT;
    unsafe fn _9(&self) -> HRESULT;
    unsafe fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn device_id(d: &IMMDevice) -> WinResult<String> {
    unsafe {
        let raw = d.GetId()?;
        let id = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        Ok(id)
    }
}

fn device_name(d: &IMMDevice) -> WinResult<String> {
    unsafe {
        let value = d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?;
        let raw = PropVariantToStringAlloc(&value)?;
        let name = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        Ok(name)
    }
}

fn devices(e: &IMMDeviceEnumerator) -> WinResult<Vec<Device>> {
    let mut out = Vec::new();
    for (flow, input) in [(eRender, false), (eCapture, true)] {
        unsafe {
            let active = e.GetDefaultAudioEndpoint(flow, eConsole).and_then(|d| device_id(&d)).unwrap_or_default();
            let list = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            for i in 0..list.GetCount()? {
                let d = list.Item(i)?;
                let id = device_id(&d)?;
                out.push(Device { active: id == active, name: device_name(&d).unwrap_or_else(|_| "Sem nome".into()), id, input });
            }
        }
    }
    Ok(out)
}

/// Sem `id`, passa para a próxima saída da lista.
fn use_device(e: &IMMDeviceEnumerator, id: &str) -> Result<(), String> {
    let all = devices(e).map_err(text)?;
    let chosen = if id.is_empty() {
        let outputs: Vec<&Device> = all.iter().filter(|d| !d.input).collect();
        let now = outputs.iter().position(|d| d.active).unwrap_or(0);
        outputs.get((now + 1) % outputs.len().max(1)).map(|d| d.id.clone())
    } else {
        all.iter().find(|d| d.id == id).map(|d| d.id.clone())
    };
    let chosen = chosen.ok_or("Este aparelho de áudio não está ligado")?;
    let wide: Vec<u16> = chosen.encode_utf16().chain([0]).collect();
    unsafe {
        let config: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL).map_err(text)?;
        for role in [eConsole, eMultimedia, eCommunications] {
            config.set_default_endpoint(PCWSTR(wide.as_ptr()), role).ok().map_err(text)?;
        }
    }
    Ok(())
}

/// Aumenta ou diminui um passo.
pub(crate) fn shift(value: f32, op: VolumeOp) -> f32 {
    (value + if op == VolumeOp::Down { -0.05 } else { 0.05 }).clamp(0.0, 1.0)
}

type OnChange = Arc<dyn Fn() + Send + Sync>;
type Reply<T> = Sender<Result<T, String>>;

enum Msg {
    Get(Target, Reply<LevelState>),
    Devices(Reply<Vec<Device>>),
    UseDevice(String, Reply<()>),
    Apps(Reply<BTreeMap<String, LevelState>>),
    Set(Target, f32, Reply<()>),
    Apply(Target, VolumeOp, Reply<()>),
    /// Mantém a lista de programas aberta e avisa quando ela muda.
    WatchApps(bool),
    AppsChanged,
    DeviceChanged,
}

pub struct Audio {
    tx: Sender<Msg>,
}

/// Vive na thread de áudio.
struct Worker {
    enumerator: Option<IMMDeviceEnumerator>,
    on_change: OnChange,
    on_mix: OnMix,
    endpoint: Option<Endpoint>,
    mic: Option<Endpoint>,
    mixer: Option<Mixer>,
    watching: bool,
}

impl Worker {
    fn bind(&mut self) {
        let bind = |flow| self.enumerator.as_ref().and_then(|e| Endpoint::bind(e, flow, &self.on_change).ok());
        (self.endpoint, self.mic) = (bind(eRender), bind(eCapture)); // Ler o volume do microfone não abre o microfone.
    }

    fn enumerator(&self) -> Result<&IMMDeviceEnumerator, String> {
        self.enumerator.as_ref().ok_or_else(|| NO_OUTPUT.to_string())
    }

    fn endpoint(&self, mic: bool) -> Result<&Endpoint, String> {
        let (found, none) = if mic { (&self.mic, NO_INPUT) } else { (&self.endpoint, NO_OUTPUT) };
        found.as_ref().ok_or_else(|| none.to_string())
    }

    /// Sem ninguém acompanhando, a lista é aberta só para este pedido.
    fn mix<T>(&mut self, f: impl FnOnce(&Mixer) -> Result<T, String>) -> Result<T, String> {
        if self.mixer.is_none() {
            let e = self.enumerator.as_ref().ok_or(NO_OUTPUT)?;
            self.mixer = Some(Mixer::open(e, &self.on_mix).map_err(text)?);
        }
        let out = f(self.mixer.as_ref().ok_or(NO_OUTPUT)?);
        if !self.watching {
            self.mixer = None;
        }
        out
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Get(Target::App(app), r) => {
                let level = self.mix(|m| m.levels().remove(&app.to_lowercase()).ok_or_else(|| format!("{app} não está tocando nenhum som")));
                let _ = r.send(level);
            }
            Msg::Get(t, r) => drop(r.send(self.endpoint(t == Target::Mic).and_then(|e| e.state().map_err(text)))),
            Msg::Devices(r) => drop(r.send(self.enumerator().and_then(|e| devices(e).map_err(text)))),
            Msg::UseDevice(id, r) => drop(r.send(self.enumerator().and_then(|e| use_device(e, &id)))),
            Msg::Apps(r) => drop(r.send(self.mix(|m| Ok(m.levels())))),
            Msg::Set(Target::App(app), v, r) => drop(r.send(self.mix(|m| m.set(&app, v)))),
            Msg::Set(t, v, r) => drop(r.send(self.endpoint(t == Target::Mic).and_then(|e| e.set(v).map_err(text)))),
            Msg::Apply(Target::App(app), op, r) => drop(r.send(self.mix(|m| m.apply(&app, op)))),
            Msg::Apply(t, op, r) => drop(r.send(self.endpoint(t == Target::Mic).and_then(|e| e.apply(op).map_err(text)))),
            Msg::WatchApps(on) => {
                self.watching = on;
                self.mixer = None;
                (self.on_change)();
            }
            Msg::AppsChanged => {
                self.mixer = None;
                (self.on_change)();
            }
            Msg::DeviceChanged => {
                self.bind();
                self.mixer = None;
                (self.on_change)();
            }
        }
    }
}

const NO_OUTPUT: &str = "Nenhuma saída de áudio encontrada";
const NO_INPUT: &str = "Nenhum microfone encontrado";

impl Audio {
    /// `on_change` é chamado quando o volume geral ou o de um programa acompanhado muda.
    pub fn start(on_change: impl Fn() + Send + Sync + 'static) -> Self {
        let (tx, rx) = channel();
        let notify = tx.clone();
        std::thread::Builder::new()
            .name("audio".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                let enumerator: Option<IMMDeviceEnumerator> =
                    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok();
                let watcher: IMMNotificationClient = DeviceWatcher(notify.clone()).into();
                if let Some(e) = &enumerator {
                    let _ = unsafe { e.RegisterEndpointNotificationCallback(&watcher) };
                }
                let on_change: OnChange = Arc::new(on_change);
                let (changed, notify) = (on_change.clone(), Mutex::new(notify));
                let on_mix: OnMix = Arc::new(move |list_changed| {
                    if list_changed {
                        let _ = notify.lock().unwrap().send(Msg::AppsChanged);
                    } else {
                        changed();
                    }
                });
                let mut worker = Worker { enumerator, on_change, on_mix, endpoint: None, mic: None, mixer: None, watching: false };
                worker.bind();
                for msg in rx {
                    worker.handle(msg);
                }
            })
            .expect("thread de áudio");
        Audio { tx }
    }

    fn ask<T>(&self, msg: impl FnOnce(Reply<T>) -> Msg) -> Result<T, String> {
        let (tx, rx) = channel();
        let gone = |_| "O controle de áudio parou".to_string();
        self.tx.send(msg(tx)).map_err(|_| gone(()))?;
        rx.recv().map_err(|_| gone(()))?
    }

    pub fn get(&self, target: Target) -> Result<LevelState, String> {
        self.ask(|r| Msg::Get(target, r))
    }

    pub fn devices(&self) -> Result<Vec<Device>, String> {
        self.ask(Msg::Devices)
    }

    /// Sem `id`, passa para a próxima saída.
    pub fn use_device(&self, id: &str) -> Result<(), String> {
        self.ask(|r| Msg::UseDevice(id.to_string(), r))
    }

    /// Programas com som na saída padrão.
    pub fn apps(&self) -> Result<BTreeMap<String, LevelState>, String> {
        self.ask(Msg::Apps)
    }

    pub fn watch_apps(&self, on: bool) {
        let _ = self.tx.send(Msg::WatchApps(on));
    }

    pub fn set(&self, target: Target, value: f32) -> Result<(), String> {
        if !value.is_finite() {
            return Err("Volume inválido".into());
        }
        self.ask(|r| Msg::Set(target, value.clamp(0.0, 1.0), r))
    }

    pub fn apply(&self, target: Target, op: VolumeOp) -> Result<(), String> {
        self.ask(|r| Msg::Apply(target, op, r))
    }
}

fn text(e: windows::core::Error) -> String {
    format!("O Windows recusou a mudança de volume: {}", e.message())
}

struct Endpoint {
    volume: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Endpoint {
    fn bind(enumerator: &IMMDeviceEnumerator, flow: EDataFlow, on_change: &OnChange) -> WinResult<Self> {
        unsafe {
            let device = enumerator.GetDefaultAudioEndpoint(flow, eConsole)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let callback: IAudioEndpointVolumeCallback = VolumeWatcher(on_change.clone()).into();
            volume.RegisterControlChangeNotify(&callback)?;
            Ok(Endpoint { volume, callback })
        }
    }

    fn state(&self) -> WinResult<LevelState> {
        unsafe {
            Ok(LevelState { value: self.volume.GetMasterVolumeLevelScalar()?, muted: self.volume.GetMute()?.as_bool() })
        }
    }

    /// Mover o volume para cima de zero também tira do mudo.
    fn set(&self, value: f32) -> WinResult<()> {
        unsafe {
            self.volume.SetMasterVolumeLevelScalar(value, std::ptr::null())?;
            if value > 0.0 && self.volume.GetMute()?.as_bool() {
                self.volume.SetMute(false, std::ptr::null())?;
            }
        }
        Ok(())
    }

    fn apply(&self, op: VolumeOp) -> WinResult<()> {
        let s = self.state()?;
        match op {
            VolumeOp::ToggleMute => unsafe { self.volume.SetMute(!s.muted, std::ptr::null()) },
            _ => self.set(shift(s.value, op)),
        }
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        let _ = unsafe { self.volume.UnregisterControlChangeNotify(&self.callback) };
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeWatcher(OnChange);

impl IAudioEndpointVolumeCallback_Impl for VolumeWatcher_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> WinResult<()> {
        (self.0)();
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceWatcher(Sender<Msg>);

impl IMMNotificationClient_Impl for DeviceWatcher_Impl {
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, role: ERole, _: &PCWSTR) -> WinResult<()> {
        if role == eConsole {
            let _ = self.0.send(Msg::DeviceChanged);
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> WinResult<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> WinResult<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> WinResult<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> WinResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Mexe no volume real por um instante: `cargo test -p deck-windows -- --ignored`
    #[test]
    #[ignore]
    fn muda_o_volume_avisa_e_restaura() {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let audio = Audio::start(move || _ = tx.lock().unwrap().send(()));
        let before = audio.get(Target::Master).unwrap();
        let target = if before.value > 0.5 { before.value - 0.02 } else { before.value + 0.02 };
        audio.set(Target::Master, target).unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let seen = audio.get(Target::Master).unwrap();
        audio.set(Target::Master, before.value).unwrap();
        if before.muted {
            audio.apply(Target::Master, VolumeOp::ToggleMute).unwrap();
        }
        assert!((seen.value - target).abs() < 0.01);
        assert!((audio.get(Target::Master).unwrap().value - before.value).abs() < 0.01);
        assert_eq!(audio.get(Target::Master).unwrap().muted, before.muted);
    }

    #[test]
    fn programa_sem_som_vira_erro_legivel() {
        let e = Audio::start(|| {}).set(Target::App("nao-existe.exe".into()), 0.5).unwrap_err();
        assert!(e.contains("nao-existe.exe") || e == NO_OUTPUT, "{e}");
    }

    #[test]
    fn lista_aparelhos_com_um_padrao_por_direcao() {
        let Ok(all) = Audio::start(|| {}).devices() else { return }; // Um PC sem áudio não tem o que listar.
        for input in [false, true] {
            let side: Vec<_> = all.iter().filter(|d| d.input == input).collect();
            assert!(side.is_empty() || side.iter().filter(|d| d.active).count() == 1, "{side:?}");
        }
        assert!(all.iter().all(|d| !d.name.is_empty()));
    }

    /// Colocar como padrão a saída que já é a padrão não muda nada e prova que a chamada existe neste Windows.
    #[test]
    #[ignore]
    fn troca_de_saida_funciona_neste_windows() {
        let audio = Audio::start(|| {});
        let now = audio.devices().unwrap().into_iter().find(|d| d.active && !d.input).unwrap();
        audio.use_device(&now.id).unwrap();
        assert!(audio.devices().unwrap().iter().any(|d| d.id == now.id && d.active));
    }
}
