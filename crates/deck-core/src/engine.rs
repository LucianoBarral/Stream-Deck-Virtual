use crate::Step;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Quem sabe executar as etapas. Navegação e pausas ficam com o motor e nunca chegam aqui.
pub trait Executor: Send + Sync {
    fn run(&self, step: &Step) -> Result<(), String>;
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "to", rename_all = "camelCase")]
pub enum Nav {
    Page { page: String },
    Back,
    Profile { profile: String },
    /// Trava ou destrava a troca automática de perfil.
    Lock,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Event {
    Started { item: String },
    Done { item: String },
    Failed { item: String, error: String },
    Cancelled { item: String },
    Nav { nav: Nav },
}

/// Recebe a superfície que originou o toque e o evento.
pub type Sink = Arc<dyn Fn(&str, Event) + Send + Sync>;

type Running = Arc<Mutex<HashMap<String, (u64, Sender<()>)>>>;

pub struct Engine {
    exec: Arc<dyn Executor>,
    sink: Sink,
    running: Running,
    next: Mutex<u64>,
}

impl Engine {
    pub fn new(exec: Arc<dyn Executor>, sink: Sink) -> Self {
        Engine { exec, sink, running: Running::default(), next: Mutex::new(0) }
    }

    /// Executa as etapas em outra thread. Tocar de novo em uma macro que está rodando a cancela.
    /// Ações de uma etapa nunca são canceladas, para toques rápidos não se perderem.
    pub fn press(&self, surface: &str, item: &str, steps: Vec<Step>) {
        if steps.is_empty() {
            return;
        }
        let (tx, rx) = channel();
        let is_macro = steps.len() > 1;
        let mut id = 0;
        if is_macro {
            let mut running = self.running.lock().unwrap();
            if let Some((_, cancel)) = running.remove(item) {
                let _ = cancel.send(());
                return;
            }
            let mut next = self.next.lock().unwrap();
            *next += 1;
            id = *next;
            running.insert(item.to_string(), (id, tx.clone()));
        }

        let (exec, sink, running) = (self.exec.clone(), self.sink.clone(), self.running.clone());
        let (surface, item) = (surface.to_string(), item.to_string());
        let (fail_surface, fail_item) = (surface.clone(), item.clone());
        let spawned = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || {
            let _keep = tx;
            sink(&surface, Event::Started { item: item.clone() });
            let end = match run(&*exec, &sink, &surface, &steps, &rx) {
                Ok(true) => Event::Done { item: item.clone() },
                Ok(false) => Event::Cancelled { item: item.clone() },
                Err(error) => Event::Failed { item: item.clone(), error },
            };
            if is_macro {
                let mut running = running.lock().unwrap();
                if running.get(&item).is_some_and(|(r, _)| *r == id) {
                    running.remove(&item);
                }
            }
            sink(&surface, end);
        });
        if let Err(e) = spawned {
            self.running.lock().unwrap().remove(&fail_item);
            (self.sink)(&fail_surface, Event::Failed { item: fail_item, error: e.to_string() });
        }
    }
}

/// `Ok(false)` significa cancelado.
fn run(exec: &dyn Executor, sink: &Sink, surface: &str, steps: &[Step], cancel: &Receiver<()>) -> Result<bool, String> {
    for step in steps {
        if cancel.try_recv() != Err(TryRecvError::Empty) {
            return Ok(false);
        }
        match step {
            Step::LockProfile => sink(surface, Event::Nav { nav: Nav::Lock }),
            Step::Page { page } => sink(surface, Event::Nav { nav: Nav::Page { page: page.clone() } }),
            Step::Back => sink(surface, Event::Nav { nav: Nav::Back }),
            Step::Profile { profile } => sink(surface, Event::Nav { nav: Nav::Profile { profile: profile.clone() } }),
            Step::Delay { ms } => {
                if cancel.recv_timeout(Duration::from_millis(*ms as u64)) != Err(RecvTimeoutError::Timeout) {
                    return Ok(false);
                }
            }
            step => exec.run(step)?,
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VolumeOp;
    use std::time::Instant;

    #[derive(Default)]
    struct Fake(Mutex<Vec<String>>);

    impl Executor for Fake {
        fn run(&self, step: &Step) -> Result<(), String> {
            let line = match step {
                Step::Open { target, .. } if target == "falha" => return Err("não encontrado".into()),
                Step::Text { text } => format!("text {text}"),
                other => format!("{other:?}"),
            };
            self.0.lock().unwrap().push(line);
            Ok(())
        }
    }

    fn setup() -> (Engine, Arc<Fake>, Receiver<Event>) {
        let fake = Arc::new(Fake::default());
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let sink: Sink = Arc::new(move |_, e| tx.lock().unwrap().send(e).unwrap());
        (Engine::new(fake.clone(), sink), fake, rx)
    }

    fn end(rx: &Receiver<Event>) -> Event {
        loop {
            let e = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            if !matches!(e, Event::Started { .. } | Event::Nav { .. }) {
                return e;
            }
        }
    }

    fn text(t: &str) -> Step {
        Step::Text { text: t.into() }
    }

    #[test]
    fn macro_roda_em_ordem_e_respeita_a_pausa() {
        let (e, fake, rx) = setup();
        let t = Instant::now();
        e.press("deck", "a", vec![text("1"), Step::Delay { ms: 60 }, text("2")]);
        assert_eq!(end(&rx), Event::Done { item: "a".into() });
        assert!(t.elapsed() >= Duration::from_millis(60));
        assert_eq!(*fake.0.lock().unwrap(), ["text 1", "text 2"]);
    }

    #[test]
    fn erro_interrompe_o_restante() {
        let (e, fake, rx) = setup();
        e.press("deck", "a", vec![Step::Open { target: "falha".into(), args: "".into() }, text("2")]);
        assert_eq!(end(&rx), Event::Failed { item: "a".into(), error: "não encontrado".into() });
        assert!(fake.0.lock().unwrap().is_empty());
    }

    #[test]
    fn segundo_toque_cancela_e_terceiro_recomeca() {
        let (e, fake, rx) = setup();
        let steps = |ms| vec![Step::Delay { ms }, text("fim")];
        e.press("deck", "a", steps(30_000));
        e.press("deck", "a", steps(30_000));
        assert_eq!(end(&rx), Event::Cancelled { item: "a".into() });
        assert!(fake.0.lock().unwrap().is_empty());
        e.press("deck", "a", steps(1));
        assert_eq!(end(&rx), Event::Done { item: "a".into() });
    }

    #[test]
    fn toques_rapidos_em_acao_simples_nao_se_perdem() {
        let (e, fake, rx) = setup();
        for _ in 0..20 {
            e.press("deck", "a", vec![Step::Volume { op: VolumeOp::Up, app: None }]);
        }
        for _ in 0..20 {
            assert_eq!(end(&rx), Event::Done { item: "a".into() });
        }
        assert_eq!(fake.0.lock().unwrap().len(), 20);
    }
}
