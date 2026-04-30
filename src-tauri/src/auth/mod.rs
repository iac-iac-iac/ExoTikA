mod crypto;
pub mod storage;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri::State;

use crypto::{generate_recovery_key, hash_fast_secret, hash_master_password, verify_password_hash};
use storage::{
    get_master_password_hash, get_pin_hash, get_recovery_hash, get_secret_answer_hash,
    keyring_has_master, load_security_config, normalize_secret_answer, persist_new_vault,
    save_security_config, store_pin_hash, store_recovery_hash, validate_master_password,
    validate_pin, verify_recovery_material,
};

const MAX_PIN_FAIL: u32 = 10;

pub struct AuthState(pub Mutex<SessionInner>);

impl Default for AuthState {
    fn default() -> Self {
        Self(Mutex::new(SessionInner {
            unlocked: false,
            last_activity: None,
        }))
    }
}

pub struct SessionInner {
    /// In-memory only; always locked after process restart.
    pub unlocked: bool,
    pub last_activity: Option<Instant>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStatus {
    pub locked: bool,
    pub pin_requires_full_password: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteSetupRequest {
    pub master_password: String,
    pub master_password_confirm: String,
    pub secret_question_hint: String,
    pub secret_answer: String,
    pub secret_answer_confirm: String,
    pub pin: String,
    pub pin_confirm: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteSetupResponse {
    pub recovery_key_display: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockSettingsResponse {
    pub lock_timeout_minutes: u32,
    pub pin_failed_attempts: u32,
    pub pin_requires_full_password: bool,
}

fn verify_master(password: &str) -> Result<(), String> {
    let phc = get_master_password_hash()?;
    if verify_password_hash(password, &phc)? {
        Ok(())
    } else {
        Err("Invalid master password".into())
    }
}

#[tauri::command]
pub fn auth_is_setup() -> Result<bool, String> {
    keyring_has_master()
}

#[tauri::command]
pub fn auth_complete_setup(
    app: AppHandle,
    state: State<AuthState>,
    req: CompleteSetupRequest,
) -> Result<CompleteSetupResponse, String> {
    if keyring_has_master()? {
        return Err("Already initialized".into());
    }
    if req.master_password != req.master_password_confirm {
        return Err("Master password fields do not match".into());
    }
    validate_master_password(&req.master_password)?;
    if req.secret_answer != req.secret_answer_confirm {
        return Err("Secret answer fields do not match".into());
    }
    if req.secret_question_hint.trim().is_empty() {
        return Err("Secret question hint is required".into());
    }
    if req.pin != req.pin_confirm {
        return Err("PIN fields do not match".into());
    }
    validate_pin(&req.pin)?;

    let master_h = hash_master_password(&req.master_password)?;
    let pin_h = hash_fast_secret(&req.pin)?;
    let sa_norm = normalize_secret_answer(&req.secret_answer);
    let secret_h = hash_fast_secret(&sa_norm)?;
    let (recovery_raw, recovery_display) = generate_recovery_key()?;
    let recovery_h = hash_fast_secret(&recovery_raw)?;

    persist_new_vault(
        &app,
        &master_h,
        &pin_h,
        &recovery_h,
        &secret_h,
        req.secret_question_hint.trim().to_string(),
    )?;

    {
        let mut ses = state.0.lock().map_err(|e| e.to_string())?;
        ses.unlocked = true;
        ses.last_activity = Some(Instant::now());
    }

    Ok(CompleteSetupResponse {
        recovery_key_display: recovery_display,
    })
}

#[tauri::command]
pub fn auth_lock(state: State<AuthState>) -> Result<(), String> {
    let mut s = state.0.lock().map_err(|e| e.to_string())?;
    s.unlocked = false;
    s.last_activity = None;
    Ok(())
}

#[tauri::command]
pub fn auth_unlock_pin(app: AppHandle, state: State<AuthState>, pin: String) -> Result<(), String> {
    let mut cfg = load_security_config(&app)?;
    if cfg.pin_requires_full_password {
        return Err("Too many PIN attempts; use your master password.".into());
    }
    validate_pin(&pin)?;
    let pin_h = get_pin_hash()?;
    if !verify_password_hash(&pin, &pin_h)? {
        cfg.pin_failed_attempts = cfg.pin_failed_attempts.saturating_add(1);
        if cfg.pin_failed_attempts >= MAX_PIN_FAIL {
            cfg.pin_requires_full_password = true;
        }
        save_security_config(&app, &cfg)?;
        return Err("Invalid PIN".into());
    }
    cfg.pin_failed_attempts = 0;
    cfg.pin_requires_full_password = false;
    save_security_config(&app, &cfg)?;

    let mut s = state.0.lock().map_err(|e| e.to_string())?;
    s.unlocked = true;
    s.last_activity = Some(Instant::now());
    Ok(())
}

#[tauri::command]
pub fn auth_unlock_password(
    app: AppHandle,
    state: State<AuthState>,
    password: String,
) -> Result<(), String> {
    verify_master(&password)?;
    let mut cfg = load_security_config(&app)?;
    cfg.pin_failed_attempts = 0;
    cfg.pin_requires_full_password = false;
    save_security_config(&app, &cfg)?;

    let mut s = state.0.lock().map_err(|e| e.to_string())?;
    s.unlocked = true;
    s.last_activity = Some(Instant::now());
    Ok(())
}

#[tauri::command]
pub fn auth_activity_tick(
    app: AppHandle,
    state: State<AuthState>,
    user_active: bool,
) -> Result<SessionStatus, String> {
    let cfg = load_security_config(&app)?;
    let mut s = state.0.lock().map_err(|e| e.to_string())?;
    if user_active && s.unlocked {
        s.last_activity = Some(Instant::now());
    }
    if s.unlocked {
        let timeout = Duration::from_secs(u64::from(cfg.lock_timeout_minutes).saturating_mul(60));
        let idle = s
            .last_activity
            .map(|t| t.elapsed() > timeout)
            .unwrap_or(true);
        if idle {
            s.unlocked = false;
            s.last_activity = None;
        }
    }
    Ok(SessionStatus {
        locked: !s.unlocked,
        pin_requires_full_password: cfg.pin_requires_full_password,
    })
}

#[tauri::command]
pub fn auth_verify_master_password(_app: AppHandle, password: String) -> Result<bool, String> {
    Ok(verify_master(&password).is_ok())
}

#[tauri::command]
pub fn auth_change_pin(
    app: AppHandle,
    password: String,
    new_pin: String,
    new_pin_confirm: String,
) -> Result<(), String> {
    verify_master(&password)?;
    if new_pin != new_pin_confirm {
        return Err("PIN confirmation does not match".into());
    }
    validate_pin(&new_pin)?;
    let pin_h = hash_fast_secret(&new_pin)?;
    store_pin_hash(&pin_h)?;
    let mut cfg = load_security_config(&app)?;
    cfg.pin_failed_attempts = 0;
    cfg.pin_requires_full_password = false;
    save_security_config(&app, &cfg)?;
    Ok(())
}

#[tauri::command]
pub fn auth_recover_pin_with_secret(
    app: AppHandle,
    master_password: String,
    secret_answer: String,
    new_pin: String,
    new_pin_confirm: String,
) -> Result<(), String> {
    verify_master(&master_password)?;
    let ans_h = get_secret_answer_hash()?;
    let norm = normalize_secret_answer(&secret_answer);
    if !verify_password_hash(&norm, &ans_h)? {
        return Err("Secret answer does not match".into());
    }
    if new_pin != new_pin_confirm {
        return Err("PIN confirmation does not match".into());
    }
    validate_pin(&new_pin)?;
    let pin_h = hash_fast_secret(&new_pin)?;
    store_pin_hash(&pin_h)?;
    let mut cfg = load_security_config(&app)?;
    cfg.pin_failed_attempts = 0;
    cfg.pin_requires_full_password = false;
    save_security_config(&app, &cfg)?;
    Ok(())
}

#[tauri::command]
pub fn auth_recover_pin_with_key(
    app: AppHandle,
    master_password: String,
    recovery_key: String,
    new_pin: String,
    new_pin_confirm: String,
) -> Result<(), String> {
    verify_master(&master_password)?;
    let rec_h = get_recovery_hash()?;
    if !verify_recovery_material(&rec_h, &recovery_key)? {
        return Err("Recovery key does not match".into());
    }
    if new_pin != new_pin_confirm {
        return Err("PIN confirmation does not match".into());
    }
    validate_pin(&new_pin)?;
    let pin_h = hash_fast_secret(&new_pin)?;
    store_pin_hash(&pin_h)?;
    let mut cfg = load_security_config(&app)?;
    cfg.pin_failed_attempts = 0;
    cfg.pin_requires_full_password = false;
    save_security_config(&app, &cfg)?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RotateRecoveryResponse {
    pub recovery_key_display: String,
}

#[tauri::command]
pub fn auth_rotate_recovery_key(password: String) -> Result<RotateRecoveryResponse, String> {
    verify_master(&password)?;
    let (raw_b32, display) = generate_recovery_key()?;
    let recovery_h = hash_fast_secret(&raw_b32)?;
    store_recovery_hash(&recovery_h)?;
    Ok(RotateRecoveryResponse {
        recovery_key_display: display,
    })
}

#[tauri::command]
pub fn auth_get_secret_hint(app: AppHandle) -> Result<String, String> {
    let cfg = load_security_config(&app)?;
    Ok(cfg.secret_question_hint)
}

#[tauri::command]
pub fn auth_get_lock_settings(app: AppHandle) -> Result<LockSettingsResponse, String> {
    let cfg = load_security_config(&app)?;
    Ok(LockSettingsResponse {
        lock_timeout_minutes: cfg.lock_timeout_minutes,
        pin_failed_attempts: cfg.pin_failed_attempts,
        pin_requires_full_password: cfg.pin_requires_full_password,
    })
}

#[tauri::command]
pub fn auth_set_lock_timeout(app: AppHandle, lock_timeout_minutes: u32) -> Result<(), String> {
    if !(1..=240).contains(&lock_timeout_minutes) {
        return Err("Lock timeout must be between 1 and 240 minutes".into());
    }
    let mut cfg = load_security_config(&app)?;
    cfg.lock_timeout_minutes = lock_timeout_minutes;
    save_security_config(&app, &cfg)?;
    Ok(())
}
