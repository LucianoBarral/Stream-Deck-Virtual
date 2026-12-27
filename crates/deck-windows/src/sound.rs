//! Sons das teclas. O tocador do Windows só é carregado no primeiro som e some quando o som acaba.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use windows::core::{Result as WinResult, HSTRING};
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;

#[derive(Default)]
struct Playing {
    next: u64,
    /// O número diferencia dois toques seguidos no mesmo arquivo.
    players: HashMap<String, (u64, MediaPlayer)>,
}

#[derive(Clone, Default)]
pub struct Sounds(Arc<Mutex<Playing>>);

/// Um nome de arquivo pode ter sinais que têm outro sentido em um endereço.
fn file_uri(path: &str) -> String {
    let path = path.replace('%', "%25").replace('#', "%23").replace('?', "%3F").replace('\\', "/");
    if path.starts_with("//") { format!("file:{path}") } else { format!("file:///{path}") }
}

impl Sounds {
    fn finish(&self, file: &str, id: u64) {
        let ended = {
            let mut p = self.0.lock().unwrap();
            if p.players.get(file).is_some_and(|(n, _)| *n == id) { p.players.remove(file) } else { None }
        };
        // Fechar o tocador dentro do próprio aviso dele pode travar.
        if let Some((_, player)) = ended {
            std::thread::spawn(move || player.Close());
        }
    }

    /// Tocar de novo um som em andamento o interrompe.
    pub fn play(&self, file: &str, volume: u8) -> Result<(), String> {
        let file = file.trim().trim_matches('"');
        if file.is_empty() {
            return Err("Escolha o arquivo de som".into());
        }
        if !Path::new(file).is_file() {
            return Err(format!("Arquivo de som não encontrado: {file}"));
        }
        let mut p = self.0.lock().unwrap();
        if let Some((_, player)) = p.players.remove(file) {
            let _ = player.Close();
            return Ok(());
        }
        p.next += 1;
        let id = p.next;
        let player = self.start(file, volume, id).map_err(|e| format!("Não foi possível tocar o som: {}", e.message()))?;
        p.players.insert(file.to_string(), (id, player));
        Ok(())
    }

    fn start(&self, file: &str, volume: u8, id: u64) -> WinResult<MediaPlayer> {
        let player = MediaPlayer::new()?;
        player.CommandManager()?.SetIsEnabled(false)?; // Um efeito não aparece como a música que está tocando.
        player.SetVolume(volume.min(100) as f64 / 100.0)?;
        let (sounds, name) = (self.clone(), file.to_string());
        player.MediaEnded(&TypedEventHandler::new(move |_, _| {
            sounds.finish(&name, id);
            Ok(())
        }))?;
        let (sounds, name) = (self.clone(), file.to_string());
        player.MediaFailed(&TypedEventHandler::new(move |_, _| {
            sounds.finish(&name, id);
            Ok(())
        }))?;
        player.SetSource(&MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(file_uri(file)))?)?)?;
        player.Play()?;
        Ok(player)
    }

    pub fn stop(&self) {
        let players = std::mem::take(&mut self.0.lock().unwrap().players);
        for (_, player) in players.into_values() {
            let _ = player.Close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn endereco_de_arquivo_com_sinais() {
        assert_eq!(file_uri(r"C:\Sons\a #1 100%.mp3"), "file:///C:/Sons/a %231 100%25.mp3");
    }

    /// Um WAV de silêncio toca até o fim e o tocador some sozinho.
    #[test]
    fn toca_ate_o_fim_e_libera() {
        let (rate, samples) = (8000u32, 1600u32);
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + samples).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(rate.to_le_bytes());
        wav.extend(rate.to_le_bytes());
        wav.extend([1, 0, 8, 0]);
        wav.extend(b"data");
        wav.extend(samples.to_le_bytes());
        wav.extend(vec![128u8; samples as usize]);
        let path = std::env::temp_dir().join(format!("deck #{}.wav", std::process::id()));
        std::fs::write(&path, wav).unwrap();

        let sounds = Sounds::default();
        sounds.play(&path.to_string_lossy(), 0).unwrap();
        assert_eq!(sounds.0.lock().unwrap().players.len(), 1);
        let limit = Instant::now() + Duration::from_secs(10);
        while !sounds.0.lock().unwrap().players.is_empty() && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(sounds.0.lock().unwrap().players.is_empty(), "o som não terminou");
        let _ = std::fs::remove_file(path);
        assert!(sounds.play(r"C:\nao\existe.mp3", 50).unwrap_err().contains("não encontrado"));
    }
}
