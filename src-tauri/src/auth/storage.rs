use keyring::Entry;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri::Manager;

use super::crypto;

pub const KEYRING_SERVICE: &str = "ExoTikA";

const KN_MASTER: &str = "master_password_phc";
const KN_PIN: &str = "pin_phc";
const KN_RECOVERY: &str = "recovery_key_phc";
const KN_SECRET_ANSWER: &str = "secret_answer_phc";
const KN_OPENROUTER: &str = "openrouter_api_key";

/// Non-secret fields persisted next to app config (hint, lock policy counters).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityConfig {
    pub version: u32,
    pub secret_question_hint: String,
    pub lock_timeout_minutes: u32,
    pub pin_failed_attempts: u32,
    /// After too many bad PINs, require full master password to unlock.
    pub pin_requires_full_password: bool,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            version: 1,
            secret_question_hint: String::new(),
            lock_timeout_minutes: 15,
            pin_failed_attempts: 0,
            pin_requires_full_password: false,
        }
    }
}

pub fn security_json_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("security.json"))
}

pub fn load_security_config(app: &AppHandle) -> Result<SecurityConfig, String> {
    let path = security_json_path(app)?;
    if !path.exists() {
        return Ok(SecurityConfig::default());
    }
    let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}

pub fn save_security_config(app: &AppHandle, cfg: &SecurityConfig) -> Result<(), String> {
    let path = security_json_path(app)?;
    let raw = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, raw).map_err(|e| e.to_string())
}

fn entry(user: &str) -> Result<Entry, String> {
    Entry::new(KEYRING_SERVICE, user).map_err(|e| e.to_string())
}

pub fn keyring_has_master() -> Result<bool, String> {
    match entry(KN_MASTER)?.get_password() {
        Ok(s) if !s.is_empty() => Ok(true),
        Ok(_) => Ok(false),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

pub fn store_master_password_hash(hash: &str) -> Result<(), String> {
    entry(KN_MASTER)?
        .set_password(hash)
        .map_err(|e| e.to_string())
}

pub fn get_master_password_hash() -> Result<String, String> {
    entry(KN_MASTER)?.get_password().map_err(|e| e.to_string())
}

pub fn store_pin_hash(hash: &str) -> Result<(), String> {
    entry(KN_PIN)?.set_password(hash).map_err(|e| e.to_string())
}

pub fn get_pin_hash() -> Result<String, String> {
    entry(KN_PIN)?.get_password().map_err(|e| e.to_string())
}

pub fn store_recovery_hash(hash: &str) -> Result<(), String> {
    entry(KN_RECOVERY)?
        .set_password(hash)
        .map_err(|e| e.to_string())
}

pub fn get_recovery_hash() -> Result<String, String> {
    entry(KN_RECOVERY)?
        .get_password()
        .map_err(|e| e.to_string())
}

pub fn store_secret_answer_hash(hash: &str) -> Result<(), String> {
    entry(KN_SECRET_ANSWER)?
        .set_password(hash)
        .map_err(|e| e.to_string())
}

pub fn get_secret_answer_hash() -> Result<String, String> {
    entry(KN_SECRET_ANSWER)?
        .get_password()
        .map_err(|e| e.to_string())
}

pub fn keyring_has_openrouter() -> Result<bool, String> {
    match entry(KN_OPENROUTER)?.get_password() {
        Ok(s) if !s.trim().is_empty() => Ok(true),
        Ok(_) => Ok(false),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

pub fn store_openrouter_key(key: &str) -> Result<(), String> {
    let t = key.trim();
    if t.is_empty() {
        return Err("API key is empty".into());
    }
    let e = entry(KN_OPENROUTER)?;
    e.set_password(t).map_err(|e| e.to_string())?;
    let read_back = e.get_password().map_err(|e| {
        format!(
            "Ключ записан, но не читается из хранилища ({e}). Проверьте политики Windows / Credential Manager."
        )
    })?;
    if read_back.trim() != t {
        return Err("Credential Manager: запись и чтение ключа не совпали — попробуйте сохранить снова.".into());
    }
    Ok(())
}

pub fn get_openrouter_key() -> Result<String, String> {
    match entry(KN_OPENROUTER)?.get_password() {
        Ok(s) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        Ok(_) => Err(
            "Ключ OpenRouter в хранилище пустой — откройте «Чат» → «Настройки чата» и сохраните ключ снова."
                .into(),
        ),
        Err(keyring::Error::NoEntry) => Err(
            "Ключ OpenRouter не найден в Credential Manager. В «Чат» → «Настройки чата» вставьте ключ и нажмите «Сохранить ключ». \
После обновления до версии с keyring `windows-native` сохраните ключ заново один раз."
                .into(),
        ),
        Err(e) => Err(e.to_string()),
    }
}

pub fn delete_openrouter_key() -> Result<(), String> {
    // keyring 3 uses delete_credential; fall back to empty string if needed.
    match entry(KN_OPENROUTER)?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Full onboarding write: all keyring secrets + config file.
pub fn persist_new_vault(
    app: &AppHandle,
    master_phc: &str,
    pin_phc: &str,
    recovery_phc: &str,
    secret_answer_phc: &str,
    hint: String,
) -> Result<(), String> {
    store_master_password_hash(master_phc)?;
    store_pin_hash(pin_phc)?;
    store_recovery_hash(recovery_phc)?;
    store_secret_answer_hash(secret_answer_phc)?;
    let cfg = SecurityConfig {
        secret_question_hint: hint,
        ..SecurityConfig::default()
    };
    save_security_config(app, &cfg)
}

pub fn normalize_secret_answer(s: &str) -> String {
    s.trim().to_lowercase()
}

pub fn validate_pin(pin: &str) -> Result<(), String> {
    if pin.len() == 6 && pin.chars().all(|c| c.is_ascii_digit()) {
        Ok(())
    } else {
        Err("PIN must be exactly 6 digits".into())
    }
}

pub fn validate_master_password(p: &str) -> Result<(), String> {
    if p.len() >= 10 {
        Ok(())
    } else {
        Err("Master password must be at least 10 characters".into())
    }
}

/// Verify recovery key material (normalized BASE32) against stored PHC.
pub fn verify_recovery_material(stored_phc: &str, user_key: &str) -> Result<bool, String> {
    let normalized = crypto::normalize_recovery_key_input(user_key);
    crypto::verify_password_hash(&normalized, stored_phc)
}
