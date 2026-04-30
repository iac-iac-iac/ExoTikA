use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use data_encoding::BASE32_NOPAD;
use rand::Rng;

/// Memory-cost–heavy params for the full master password (OWASP-ish baseline).
pub fn hash_master_password(password: &str) -> Result<String, String> {
    hash_with_params(
        password,
        Params::new(128 * 1024, 3, 4, None).map_err(|e| e.to_string())?,
    )
}

/// Lighter Argon2id for PIN / recovery / secret-answer material.
pub fn hash_fast_secret(secret: &str) -> Result<String, String> {
    hash_with_params(
        secret,
        Params::new(64 * 1024, 3, 2, None).map_err(|e| e.to_string())?,
    )
}

fn hash_with_params(password: &str, params: Params) -> Result<String, String> {
    let salt = SaltString::generate(&mut rand::thread_rng());
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

pub fn verify_password_hash(password: &str, phc: &str) -> Result<bool, String> {
    let parsed = PasswordHash::new(phc).map_err(|e| e.to_string())?;
    let argon2 = Argon2::default();
    Ok(argon2.verify_password(password.as_bytes(), &parsed).is_ok())
}

/// 128-bit random recovery key; BASE32 (no pad), shown in groups of 4 (Crockford-like UX).
pub fn generate_recovery_key() -> Result<(String, String), String> {
    let mut raw = [0u8; 16];
    rand::thread_rng().fill(&mut raw);
    let encoded = BASE32_NOPAD.encode(&raw);
    let display = format_recovery_key_display(&encoded);
    Ok((encoded, display))
}

fn format_recovery_key_display(encoded: &str) -> String {
    encoded
        .chars()
        .collect::<Vec<_>>()
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-")
}

/// Normalize user-typed recovery key (ignore separators and case).
pub fn normalize_recovery_key_input(user: &str) -> String {
    user.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_hash_roundtrip() {
        let h = hash_master_password("correct-horse-battery").unwrap();
        assert!(verify_password_hash("correct-horse-battery", &h).unwrap());
        assert!(!verify_password_hash("wrong", &h).unwrap());
    }

    #[test]
    fn recovery_normalize() {
        let n = normalize_recovery_key_input(" ab-cd \n ef12 ");
        assert_eq!(n, "ABCDEF12");
    }
}
