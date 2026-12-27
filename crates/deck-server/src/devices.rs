//! Identidade do PC e aparelhos pareados.

use base64::prelude::{Engine, BASE64_STANDARD};
use deck_core::store::write_atomic;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("gerador aleatório do sistema");
    b
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// Certificado próprio do PC. O aparelho confia nele pela impressão digital, não por uma autoridade.
#[derive(Serialize, Deserialize)]
pub struct Identity {
    cert: String,
    key: String,
}

impl Identity {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let path = dir.join("identity.json");
        if let Some(id) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
            return Ok(id);
        }
        let pair = rcgen::generate_simple_self_signed(["deck.local".to_string()]).map_err(|e| e.to_string())?;
        let id = Identity {
            cert: BASE64_STANDARD.encode(pair.cert.der()),
            key: BASE64_STANDARD.encode(pair.key_pair.serialize_der()),
        };
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        write_atomic(&path, &serde_json::to_vec(&id).unwrap()).map_err(|e| e.to_string())?;
        Ok(id)
    }

    /// Certificado e chave em DER.
    pub fn der(&self) -> Result<(Vec<u8>, Vec<u8>), String> {
        let decode = |s: &str| BASE64_STANDARD.decode(s).map_err(|e| e.to_string());
        Ok((decode(&self.cert)?, decode(&self.key)?))
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    key_hash: String,
}

pub struct Devices {
    path: PathBuf,
    list: Mutex<Vec<Device>>,
}

impl Devices {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("devices.json");
        let list = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Devices { path, list: Mutex::new(list) }
    }

    pub fn all(&self) -> Vec<Device> {
        self.list.lock().unwrap().clone()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.list.lock().unwrap().iter().any(|d| d.id == id)
    }

    fn save(&self, list: &[Device]) -> Result<(), String> {
        write_atomic(&self.path, &serde_json::to_vec_pretty(list).unwrap())
            .map_err(|e| format!("Não foi possível salvar os aparelhos: {e}"))
    }

    /// Cria um aparelho e devolve o id e a chave. Só o hash da chave é guardado.
    pub fn add(&self, name: &str) -> Result<(String, String), String> {
        let (id, key) = (hex(&random::<8>()), hex(&random::<32>()));
        let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
        let name = if name.trim().is_empty() { "Aparelho Android".into() } else { name.trim().to_string() };
        let mut list = self.list.lock().unwrap();
        let mut next = list.clone();
        next.push(Device { id: id.clone(), name, key_hash: hex(&Sha256::digest(&key)) });
        self.save(&next)?;
        *list = next;
        Ok((id, key))
    }

    pub fn verify(&self, id: &str, key: &str) -> bool {
        let hash = hex(&Sha256::digest(key));
        self.list.lock().unwrap().iter().any(|d| d.id == id && d.key_hash == hash)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let mut list = self.list.lock().unwrap();
        let next: Vec<Device> = list.iter().filter(|d| d.id != id).cloned().collect();
        self.save(&next)?;
        *list = next;
        Ok(())
    }
}
