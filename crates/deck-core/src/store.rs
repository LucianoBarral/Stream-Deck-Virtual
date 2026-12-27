use crate::Config;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Store {
    dir: PathBuf,
}

pub struct Loaded {
    pub config: Config,
    /// Aviso para o usuário quando algo precisou ser recuperado.
    pub notice: Option<String>,
}

fn read(path: &Path) -> Result<Config, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let config = serde_json::from_slice::<Config>(&bytes).map_err(|e| e.to_string())?.upgrade();
    config.validate()?;
    Ok(config)
}

/// Grava em um arquivo temporário e renomeia, para uma queda de energia não deixar metade do arquivo.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, path)
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Store { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn main(&self) -> PathBuf {
        self.dir.join("config.json")
    }

    fn backup(&self) -> PathBuf {
        self.dir.join("config.bak.json")
    }

    pub fn load(&self) -> Loaded {
        let main = self.main();
        let problem = match fs::metadata(&main) {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            _ => match read(&main) {
                Ok(config) => return Loaded { config, notice: None },
                Err(e) => Some(e),
            },
        };
        let kept = problem.as_ref().map(|_| {
            let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let name = format!("config.problema-{secs}.json");
            match fs::rename(&main, self.dir.join(&name)) {
                Ok(()) => format!("O arquivo original foi guardado como {name}."),
                Err(e) => format!("Não foi possível guardar o arquivo original: {e}."),
            }
        });
        let (config, source) = match read(&self.backup()) {
            Ok(c) => (c, "O último backup válido foi carregado."),
            Err(_) => (Config::default(), "A configuração inicial foi carregada."),
        };
        let notice = problem.map(|p| format!("A configuração tinha um problema ({p}). {source} {}", kept.unwrap_or_default()));
        Loaded { config, notice }
    }

    pub fn save(&self, config: &Config) -> Result<(), String> {
        config.validate()?;
        let bytes = serde_json::to_vec_pretty(config).map_err(|e| e.to_string())?;
        let fail = |e: std::io::Error| format!("Não foi possível salvar: {e}");
        fs::create_dir_all(&self.dir).map_err(fail)?;
        // Só um arquivo válido pode virar backup.
        if let Ok(previous) = read(&self.main()) {
            if previous == *config {
                return Ok(());
            }
            fs::copy(self.main(), self.backup()).map_err(fail)?;
        }
        write_atomic(&self.main(), &bytes).map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp() -> Store {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("deck-core-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    #[test]
    fn salva_e_carrega() {
        let s = temp();
        let mut c = Config::default();
        c.profiles[0].name = "Jogos".into();
        s.save(&c).unwrap();
        let l = s.load();
        assert_eq!(l.config, c);
        assert!(l.notice.is_none());
    }

    #[test]
    fn primeira_execucao_nao_mostra_aviso() {
        assert!(temp().load().notice.is_none());
    }

    #[test]
    fn arquivo_corrompido_usa_backup_e_e_preservado() {
        let s = temp();
        let mut c = Config::default();
        c.profiles[0].name = "Antigo".into();
        s.save(&c).unwrap();
        c.profiles[0].name = "Novo".into();
        s.save(&c).unwrap();
        fs::write(s.main(), "{ quebrado").unwrap();

        let l = s.load();
        assert_eq!(l.config.profiles[0].name, "Antigo");
        assert!(l.notice.unwrap().contains("backup"));
        let kept = fs::read_dir(s.dir()).unwrap().flatten().find(|f| f.file_name().to_string_lossy().contains("problema"));
        assert_eq!(fs::read_to_string(kept.unwrap().path()).unwrap(), "{ quebrado");
    }

    #[test]
    fn configuracao_invalida_nao_toca_o_disco() {
        let s = temp();
        s.save(&Config::default()).unwrap();
        let mut bad = Config::default();
        bad.active_profile = "x".into();
        assert!(s.save(&bad).is_err());
        assert_eq!(s.load().config, Config::default());
    }
}
