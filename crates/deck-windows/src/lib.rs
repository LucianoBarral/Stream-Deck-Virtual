//! Ações do Windows usadas pelo deck.

mod apps;
mod audio;
mod brightness;
mod desk;
mod input;
mod launch;
mod playing;
mod sound;
mod system;
mod web;

pub use apps::{watch_focus, window_apps};
pub use audio::{Audio, Device, LevelState, Target};
pub use brightness::Brightness;
pub use input::{parse_hotkey, remember_target};

pub use launch::{app_icon, installed_apps, AppIcon, InstalledApp};
pub use playing::{Player, Track};
pub use system::{battery, beep, disk, load_secret, ram, save_secret, Cpu, Gpu, Net};

use deck_core::Step;

/// Ações do Windows. O OBS fica por conta de quem usa.
pub struct Windows {
    pub audio: Audio,
    pub brightness: Brightness,
    pub sounds: sound::Sounds,
}

impl Windows {
    /// Executa uma etapa que depende só do Windows. Níveis e OBS são resolvidos por quem usa.
    pub fn run(&self, step: &Step) -> Result<(), String> {
        match step {
            Step::Open { target, args } => launch::open(target, args),
            Step::Hotkey { keys } => input::hotkey(keys),
            Step::Text { text } => input::text(text),
            Step::Media { command } => input::media(*command),
            Step::Volume { op, app } => self.audio.apply(app.as_deref().map_or(Target::Master, |a| Target::App(a.into())), *op),
            Step::Mic { op } => self.audio.apply(Target::Mic, *op),
            Step::Device { id, .. } => self.audio.use_device(id),
            Step::Sound { file, volume } => self.sounds.play(file, *volume),
            Step::StopSounds => {
                self.sounds.stop();
                Ok(())
            }
            Step::System { op } => desk::system(*op),
            Step::Window { op, app } => desk::window(*op, app),
            Step::Mouse { op } => desk::mouse(*op),
            Step::Web { url, method, body } => web::call(url, *method, body),
            Step::Obs { .. } | Step::Level { .. } => Err("Etapa sem quem a execute".into()),
            Step::Page { .. } | Step::Back | Step::Profile { .. } | Step::LockProfile | Step::Delay { .. } => Ok(()),
        }
    }
}
