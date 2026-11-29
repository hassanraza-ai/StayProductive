//! Local password hashing for lock mode (`strict-and-lock.md` §6).
//!
//! Argon2id with m=64 MiB, t=3, p=1, a 32-byte output and a per-record salt.
//! The PHC string is stored in the local database; it gates in-app actions and
//! is explicitly **not** encryption of usage data.

use argon2::{Algorithm, Argon2, Params, Version};
use password_hash::phc::PasswordHash;
use password_hash::{PasswordHasher, PasswordVerifier};

use crate::error::{Error, Result};

const MIN_LENGTH: usize = 6;
const MEMORY_KIB: u32 = 64 * 1024;
const ITERATIONS: u32 = 3;
const PARALLELISM: u32 = 1;
const OUTPUT_LEN: usize = 32;

fn params() -> Result<Params> {
    Params::new(MEMORY_KIB, ITERATIONS, PARALLELISM, Some(OUTPUT_LEN))
        .map_err(|error| Error::InvalidRule(format!("password parameters: {error}")))
}

/// Hash a password into a PHC string. A fresh ULID supplies the 16-byte salt.
pub fn hash_password(password: &str) -> Result<String> {
    if password.chars().count() < MIN_LENGTH {
        return Err(Error::InvalidRule(
            "a password needs at least 6 characters".into(),
        ));
    }
    if password.chars().count() > 128 {
        return Err(Error::InvalidRule(
            "a password cannot exceed 128 characters".into(),
        ));
    }
    let salt = ulid::Ulid::new().to_bytes();
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params()?);
    let hash = argon
        .hash_password_with_salt(password.as_bytes(), &salt)
        .map_err(|error| Error::InvalidRule(format!("password hashing: {error}")))?;
    Ok(hash.to_string())
}

/// Verify a password against a stored PHC string.
pub fn verify_password(stored: &str, password: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_round_trips_and_rejects_wrong_or_short_values() {
        let hash = hash_password("correct horse battery").expect("hash");
        assert!(hash.starts_with("$argon2id$"), "{hash}");
        assert!(verify_password(&hash, "correct horse battery"));
        assert!(!verify_password(&hash, "wrong"));
        assert!(hash_password("short").is_err());
        assert!(hash_password(&"x".repeat(129)).is_err());
    }

    #[test]
    fn two_hashes_of_the_same_password_differ() {
        assert_ne!(
            hash_password("same password").expect("hash"),
            hash_password("same password").expect("hash")
        );
    }
}
