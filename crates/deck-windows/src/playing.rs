//! O que está tocando, de qualquer programa que aparece nos controles de mídia do Windows.

use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use windows::core::Result as WinResult;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

const MAX_COVER: u64 = 512 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub cover: Option<Vec<u8>>,
}

enum Msg {
    Session,
    Changed,
    Stop,
}

/// Acompanha a mídia enquanto existir.
pub struct Player(Sender<Msg>);

impl Player {
    pub fn start(on_change: impl Fn(Option<Track>) + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let notify = tx.clone();
        let _ = std::thread::Builder::new().name("midia".into()).stack_size(512 * 1024).spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let Ok(manager) = Manager::RequestAsync().and_then(|op| op.get()) else { return on_change(None) };
            let tx = notify.clone();
            let token = manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                let _ = tx.send(Msg::Session);
                Ok(())
            }));
            let mut current = Watched::open(&manager, &notify);
            let mut last = None;
            loop {
                let track = current.as_ref().and_then(|w| read(&w.session).ok()).filter(|t| !t.title.is_empty());
                if track != last {
                    on_change(track.clone());
                    last = track;
                }
                let Ok(mut msg) = rx.recv() else { break };
                // Trocar de música gera vários avisos seguidos.
                loop {
                    match msg {
                        Msg::Session => current = Watched::open(&manager, &notify),
                        Msg::Changed => {}
                        Msg::Stop => {
                            if let Ok(t) = token {
                                let _ = manager.RemoveCurrentSessionChanged(t);
                            }
                            return;
                        }
                    }
                    match rx.recv_timeout(Duration::from_millis(80)) {
                        Ok(next) => msg = next,
                        Err(_) => break,
                    }
                }
            }
        });
        Player(tx)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.0.send(Msg::Stop);
    }
}

struct Watched {
    session: Session,
    media: WinResult<i64>,
    playback: WinResult<i64>,
}

impl Watched {
    fn open(manager: &Manager, notify: &Sender<Msg>) -> Option<Self> {
        let session = manager.GetCurrentSession().ok()?;
        let (a, b) = (notify.clone(), notify.clone());
        let media = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = a.send(Msg::Changed);
            Ok(())
        }));
        let playback = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = b.send(Msg::Changed);
            Ok(())
        }));
        Some(Watched { session, media, playback })
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        if let Ok(t) = self.media {
            let _ = self.session.RemoveMediaPropertiesChanged(t);
        }
        if let Ok(t) = self.playback {
            let _ = self.session.RemovePlaybackInfoChanged(t);
        }
    }
}

fn read(session: &Session) -> WinResult<Track> {
    let info = session.TryGetMediaPropertiesAsync()?.get()?;
    let cover = || -> WinResult<Vec<u8>> {
        let stream = info.Thumbnail()?.OpenReadAsync()?.get()?;
        let size = stream.Size()?;
        if size > MAX_COVER {
            return Ok(Vec::new());
        }
        let buffer = stream.ReadAsync(&Buffer::Create(size as u32)?, size as u32, InputStreamOptions::None)?.get()?;
        let mut bytes = vec![0; buffer.Length()? as usize];
        DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
        Ok(bytes)
    };
    Ok(Track {
        title: info.Title()?.to_string(),
        artist: info.Artist()?.to_string(),
        playing: session.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing,
        cover: cover().ok().filter(|c| !c.is_empty()),
    })
}
