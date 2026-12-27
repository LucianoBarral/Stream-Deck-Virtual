//! Brilho dos monitores pelo cabo de vídeo (DDC/CI).
//! Cada pedido leva dezenas de milissegundos, então uma thread própria aplica só o valor mais novo.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::BOOL;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

/// O monitor precisa deste respiro entre dois comandos. Sem ele, o seguinte falha.
const REST: Duration = Duration::from_millis(50);

/// Sem pedidos novos por este tempo, o controle parou de girar.
const SETTLE: Duration = Duration::from_millis(250);

type Known = Arc<Mutex<Option<f32>>>;

pub struct Brightness {
    /// `None` pede para ler o brilho de novo.
    tx: Sender<Option<f32>>,
    known: Known,
    locked: Arc<AtomicBool>,
}

/// Chama `f` com cada monitor que responde e os limites dele. Os monitores são soltos no fim.
fn each_monitor(mut f: impl FnMut(&PHYSICAL_MONITOR, [u32; 3])) {
    unsafe extern "system" fn found(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        (*(out.0 as *mut Vec<HMONITOR>)).push(m);
        true.into()
    }
    let mut screens: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(found), LPARAM(&mut screens as *mut _ as isize));
        for screen in screens {
            let mut count = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(screen, &mut count).is_err() || count == 0 {
                continue;
            }
            let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(screen, &mut monitors).is_err() {
                continue;
            }
            for m in &monitors {
                let [mut min, mut now, mut max] = [0u32; 3];
                if GetMonitorBrightness(m.hPhysicalMonitor, &mut min, &mut now, &mut max) != 0 && max > min {
                    f(m, [min, now, max]);
                }
            }
            let _ = DestroyPhysicalMonitors(&monitors);
        }
    }
}

/// Uma falha isolada é comum em DDC/CI: só desiste depois de algumas.
fn insist<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
    (0..4).find_map(|n| {
        std::thread::sleep(REST * n);
        f()
    })
}

fn read() -> Option<f32> {
    let mut first = None;
    each_monitor(|_, [min, now, max]| {
        first.get_or_insert(now.saturating_sub(min) as f32 / (max - min) as f32);
    });
    first
}

fn write(value: f32) -> bool {
    let mut done = false;
    each_monitor(|m, [min, _, max]| {
        std::thread::sleep(REST);
        let raw = min + ((max - min) as f32 * value).round() as u32;
        done |= unsafe { SetMonitorBrightness(m.hPhysicalMonitor, raw) } != 0;
    });
    done
}

impl Brightness {
    pub fn start(on_change: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel::<Option<f32>>();
        let known = Known::default();
        let locked = Arc::<AtomicBool>::default();
        let (shared, stuck) = (known.clone(), locked.clone());
        let _ = std::thread::Builder::new().name("brilho".into()).stack_size(256 * 1024).spawn(move || {
            let mut next = rx.recv().ok();
            while let Some(mut wanted) = next.take() {
                while let Ok(newer) = rx.try_recv() {
                    wanted = newer.or(wanted);
                }
                if let Some(v) = wanted {
                    insist(|| write(v).then_some(()));
                }
                // Com o controle ainda girando, vai direto para o próximo valor. Parado, confere o que o monitor fez.
                next = rx.recv_timeout(SETTLE).ok();
                if next.is_none() {
                    let now = insist(read);
                    let ignored = matches!((wanted, now), (Some(v), Some(n)) if (v - n).abs() > 0.02);
                    next = rx.try_recv().ok();
                    if next.is_none() {
                        *shared.lock().unwrap() = now;
                        if wanted.is_some() {
                            stuck.store(ignored, Relaxed);
                        }
                        on_change();
                        next = rx.recv().ok();
                    }
                }
            }
        });
        Brightness { tx, known, locked }
    }

    pub fn refresh(&self) {
        let _ = self.tx.send(None);
    }

    /// `None` enquanto não leu, ou se nenhum monitor aceita o controle.
    pub fn get(&self) -> Option<f32> {
        *self.known.lock().unwrap()
    }

    /// O monitor respondeu que sim e não mudou nada: algum modo dele travou o brilho.
    pub fn locked(&self) -> bool {
        self.locked.load(Relaxed)
    }

    pub fn set(&self, value: f32) -> Result<(), String> {
        let value = value.clamp(0.0, 1.0);
        *self.known.lock().unwrap() = Some(value);
        self.tx.send(Some(value)).map_err(|_| "O controle de brilho parou".into())
    }

    /// Lê na hora se ainda não sabe o valor atual.
    pub fn current(&self) -> Result<f32, String> {
        self.get().or_else(|| insist(read)).ok_or_else(|| "Nenhum monitor aceita controle de brilho. Ligue o DDC/CI no menu dele.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mexe no monitor de verdade, em até 6%, e devolve o brilho que estava.
    #[test]
    #[ignore]
    fn girar_rapido_nao_perde_o_monitor() {
        let before = insist(read).expect("nenhum monitor com DDC/CI");
        let b = Brightness::start(|| ());
        let to = if before > 0.5 { before - 0.06 } else { before + 0.06 };
        for i in 0..60 {
            b.set(before + (to - before) * i as f32 / 59.0).unwrap();
            std::thread::sleep(Duration::from_millis(16));
            assert!(b.get().is_some(), "perdeu o monitor no passo {i}");
        }
        std::thread::sleep(Duration::from_millis(1200));
        let reached = insist(read);
        // Há monitores que aceitam o comando e o ignoram. O app precisa perceber e mostrar o valor verdadeiro.
        if b.locked() {
            println!("monitor travado em {reached:?}");
            assert_eq!(b.get(), reached);
        } else {
            assert!((reached.unwrap() - to).abs() < 0.02, "{reached:?} em vez de {to}");
        }
        b.set(before).unwrap();
        std::thread::sleep(Duration::from_millis(1200));
        let after = insist(read);
        assert!(b.get().is_some());
        assert!((after.unwrap() - before).abs() < 0.02, "{after:?} em vez de {before}");
    }
}
