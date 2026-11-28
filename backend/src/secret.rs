use std::fs;
use std::io::Write;
use std::path::Path;

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use anyhow::{Context, Result};
use base64::Engine;
use rand::RngCore;

use crate::config::Config;

const NONCE_BYTES: usize = 12;
const KEY_BYTES: usize = 32;

#[derive(Clone)]
pub struct SecretBox {
    cipher: Aes256Gcm,
}

impl SecretBox {
    pub fn load_or_create(config: &Config) -> Result<Self> {
        let key = if let Some(encoded) = &config.secret_key {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded.trim())
                .context("HOMEBASE_SECRET_KEY must be base64")?;
            if bytes.len() != KEY_BYTES {
                anyhow::bail!(
                    "HOMEBASE_SECRET_KEY must decode to {KEY_BYTES} bytes, got {}",
                    bytes.len()
                );
            }
            let mut key = [0u8; KEY_BYTES];
            key.copy_from_slice(&bytes);
            key
        } else {
            Self::load_or_generate_file(&config.secret_key_path())?
        };

        Ok(Self::from_key(key))
    }

    pub fn from_key(key: [u8; KEY_BYTES]) -> Self {
        let cipher = Aes256Gcm::new_from_slice(&key).expect("32-byte key");
        Self { cipher }
    }

    fn load_or_generate_file(path: &Path) -> Result<[u8; KEY_BYTES]> {
        if path.exists() {
            let bytes =
                fs::read(path).with_context(|| format!("reading secret key {}", path.display()))?;
            if bytes.len() != KEY_BYTES {
                anyhow::bail!(
                    "secret key {} must contain exactly {KEY_BYTES} bytes",
                    path.display()
                );
            }
            let mut key = [0u8; KEY_BYTES];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        }

        let mut key = [0u8; KEY_BYTES];
        rand::rngs::OsRng.fill_bytes(&mut key);

        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .with_context(|| format!("creating secret key {}", path.display()))?;
        file.write_all(&key)?;
        file.sync_all()?;
        drop(file);

        restrict_permissions(path)?;
        Ok(key)
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<(Vec<u8>, Vec<u8>)> {
        let mut nonce_bytes = [0u8; NONCE_BYTES];
        rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = self
            .cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|_| anyhow::anyhow!("encrypting secret"))?;
        Ok((ciphertext, nonce_bytes.to_vec()))
    }

    pub fn decrypt(&self, ciphertext: &[u8], nonce_bytes: &[u8]) -> Result<String> {
        if nonce_bytes.len() != NONCE_BYTES {
            anyhow::bail!("invalid secret nonce length");
        }
        let nonce = Nonce::from_slice(nonce_bytes);
        let plaintext = self
            .cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| anyhow::anyhow!("decrypting secret failed"))?;
        String::from_utf8(plaintext).context("decrypted secret is not UTF-8")
    }
}

pub fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "••••".to_string();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{prefix}…{suffix}")
}

fn restrict_permissions(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(path)?.permissions();
        permissions.set_mode(0o600);
        fs::set_permissions(path, permissions)?;
    }

    #[cfg(windows)]
    {
        // Best effort: remove inherited ACLs and grant only the current user.
        if let Ok(user) = std::env::var("USERNAME") {
            let _ = std::process::Command::new("icacls")
                .arg(path)
                .arg("/inheritance:r")
                .arg("/grant:r")
                .arg(format!("{user}:F"))
                .output();
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypts_and_decrypts() {
        let secret = SecretBox::from_key([7u8; 32]);
        let (ciphertext, nonce) = secret.encrypt("sk-super-secret").expect("encrypt");
        assert_ne!(ciphertext, b"sk-super-secret");
        let plaintext = secret.decrypt(&ciphertext, &nonce).expect("decrypt");
        assert_eq!(plaintext, "sk-super-secret");
    }

    #[test]
    fn rejects_wrong_nonce() {
        let secret = SecretBox::from_key([9u8; 32]);
        let (ciphertext, _) = secret.encrypt("value").expect("encrypt");
        assert!(secret.decrypt(&ciphertext, &[0u8; 12]).is_err());
    }

    #[test]
    fn masks_keys_without_leaking_middle() {
        assert_eq!(mask_key("sk-1234567890abcd"), "sk-1…abcd");
        assert_eq!(mask_key("short"), "••••");
    }
}
