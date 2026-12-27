//! Uso do PC, senha guardada e som de aviso.

use std::time::Instant;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::NetworkManagement::IpHelper::{GetBestInterface, GetIfEntry2, MIB_IF_ROW2};
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::WindowsAndMessaging::MB_ICONEXCLAMATION;

/// Mede a CPU entre uma leitura e a seguinte.
#[derive(Default)]
pub struct Cpu {
    last: Option<(u64, u64)>,
}

impl Cpu {
    /// De 0 a 1. A primeira leitura não tem com o que comparar.
    pub fn sample(&mut self) -> Option<f32> {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        let n = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        let now = (n(idle), n(kernel) + n(user)); // O tempo do kernel já inclui o ocioso.
        let (idle0, total0) = self.last.replace(now)?;
        let total = now.1.checked_sub(total0).filter(|t| *t > 0)?;
        Some((1.0 - now.0.saturating_sub(idle0) as f32 / total as f32).clamp(0.0, 1.0))
    }
}

/// Memória em uso e total, em bytes.
pub fn ram() -> Option<(u64, u64)> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    Some((m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys))
}

/// Uso do 3D da placa de vídeo, somando todos os programas. É o número do Gerenciador de Tarefas.
pub struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

// Os identificadores são só números e ficam em uma thread por vez.
unsafe impl Send for Gpu {}

impl Gpu {
    pub fn open() -> Option<Self> {
        let mut g = Gpu { query: PDH_HQUERY::default(), counter: PDH_HCOUNTER::default() };
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut g.query) != 0 {
                return None;
            }
            let path = w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage");
            (PdhAddEnglishCounterW(g.query, path, 0, &mut g.counter) == 0 && PdhCollectQueryData(g.query) == 0).then_some(g)
        }
    }

    /// De 0 a 1, desde a leitura anterior.
    pub fn sample(&self) -> Option<f32> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut bytes, mut count) = (0, 0);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None);
            if bytes == 0 {
                return Some(0.0);
            }
            // O texto dos nomes vem no mesmo bloco, depois dos valores.
            let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items)) != 0 {
                return None;
            }
            let list = std::slice::from_raw_parts(items, count as usize);
            let sum: f64 = list.iter().filter(|i| i.FmtValue.CStatus == 0).map(|i| i.FmtValue.Anonymous.doubleValue).sum();
            Some((sum as f32 / 100.0).clamp(0.0, 1.0))
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Velocidade da conexão usada para sair para a internet.
#[derive(Default)]
pub struct Net {
    last: Option<(Instant, u32, u64, u64)>,
}

impl Net {
    /// Bytes por segundo recebidos e enviados. A primeira leitura não tem com o que comparar.
    pub fn sample(&mut self) -> Option<(f64, f64)> {
        let mut row = MIB_IF_ROW2::default();
        unsafe {
            if GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut row.InterfaceIndex) != 0 || GetIfEntry2(&mut row).is_err() {
                self.last = None;
                return None;
            }
        }
        let now = (Instant::now(), row.InterfaceIndex, row.InOctets, row.OutOctets);
        let old = self.last.replace(now).filter(|o| o.1 == now.1)?;
        let secs = (now.0 - old.0).as_secs_f64().max(0.001);
        Some((now.2.saturating_sub(old.2) as f64 / secs, now.3.saturating_sub(old.3) as f64 / secs))
    }
}

/// Espaço livre e total do disco do Windows, em bytes.
pub fn disk() -> Option<(u64, u64)> {
    let (mut free, mut total) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut free), Some(&mut total), None) }.ok()?;
    Some((free, total))
}

/// Carga de 0 a 1 e se está na tomada. `None` em um PC sem bateria.
pub fn battery() -> Option<(f32, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    (s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent as f32 / 100.0, s.ACLineStatus == 1))
}

pub fn beep() {
    let _ = unsafe { MessageBeep(MB_ICONEXCLAMATION) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Guarda no Gerenciador de Credenciais do Windows. Um valor vazio apaga.
pub fn save_secret(name: &str, value: &str) -> Result<(), String> {
    let mut target = wide(name);
    if value.is_empty() {
        let _ = unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) };
        return Ok(());
    }
    let mut blob = value.as_bytes().to_vec();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&credential, 0) }.map_err(|e| format!("O Windows não guardou a senha: {}", e.message()))
}

pub fn load_secret(name: &str) -> Option<String> {
    let target = wide(name);
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut found).ok()?;
        let c = &*found;
        let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
        CredFree(found as *const _);
        String::from_utf8(bytes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_cpu_e_memoria() {
        let mut cpu = Cpu::default();
        assert_eq!(cpu.sample(), None);
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!((0.0..=1.0).contains(&cpu.sample().unwrap()));
        let (used, total) = ram().unwrap();
        assert!(used > 0 && used < total);
        let (free, total) = disk().unwrap();
        assert!(free > 0 && free < total);
        if let Some((level, _)) = battery() {
            assert!((0.0..=1.0).contains(&level));
        }
    }

    #[test]
    fn le_placa_de_video_e_rede() {
        let (gpu, mut net) = (Gpu::open(), Net::default());
        assert_eq!(net.sample(), None);
        std::thread::sleep(std::time::Duration::from_millis(300));
        if let Some(g) = gpu {
            assert!((0.0..=1.0).contains(&g.sample().unwrap()));
        }
        if let Some((down, up)) = net.sample() {
            assert!(down >= 0.0 && up >= 0.0);
        }
    }

    #[test]
    fn guarda_le_e_apaga_um_segredo() {
        let name = format!("StreamDeckVirtual/teste-{}", std::process::id());
        save_secret(&name, "çã 123").unwrap();
        assert_eq!(load_secret(&name).as_deref(), Some("çã 123"));
        save_secret(&name, "").unwrap();
        assert_eq!(load_secret(&name), None);
    }
}
