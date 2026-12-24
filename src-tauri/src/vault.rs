//! Encryption for statistics that leave this computer. Keys are random, so
//! there is no password to guess; they travel as a code the user copies.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chacha20poly1305::{
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
    XChaCha20Poly1305, XNonce,
};

pub type Key = [u8; 32];

/// Different, so that your own key cannot be handed out as a team invite.
pub const STATS_CODE: &str = "mis-stats-";
pub const TEAM_CODE: &str = "mis-team-";

const MAGIC: &[u8] = b"MIS1";
const NONCE_BYTES: usize = 24;

pub fn new_key() -> Key {
    XChaCha20Poly1305::generate_key(&mut OsRng).into()
}

pub fn to_code(prefix: &str, key: &Key) -> String {
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(key))
}

pub fn from_code(prefix: &str, code: &str) -> Result<Key, String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let wanted = if prefix == TEAM_CODE {
        "a team invite code (it starts with mis-team-)"
    } else {
        "a statistics key (it starts with mis-stats-)"
    };
    code.strip_prefix(prefix)
        .and_then(|body| URL_SAFE_NO_PAD.decode(body).ok())
        .and_then(|bytes| Key::try_from(bytes).ok())
        .ok_or_else(|| format!("That is not {wanted}."))
}

/// `context` ties a file to its name, so a renamed or moved copy is rejected.
pub fn seal(key: &Key, context: &str, plain: &[u8]) -> Result<Vec<u8>, String> {
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let sealed = XChaCha20Poly1305::new(key.into())
        .encrypt(
            &nonce,
            Payload {
                msg: plain,
                aad: context.as_bytes(),
            },
        )
        .map_err(|_| "Could not encrypt the statistics.".to_string())?;
    Ok([MAGIC, &nonce[..], &sealed[..]].concat())
}

pub fn open(key: &Key, context: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let locked = || "Could not decrypt: a different key, or a damaged file.".to_string();
    let rest = bytes.strip_prefix(MAGIC).ok_or_else(locked)?;
    if rest.len() < NONCE_BYTES {
        return Err(locked());
    }
    let (nonce, sealed) = rest.split_at(NONCE_BYTES);
    XChaCha20Poly1305::new(key.into())
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: sealed,
                aad: context.as_bytes(),
            },
        )
        .map_err(|_| locked())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_key_and_name_open_a_file() {
        let key = new_key();
        let sealed = seal(&key, "stats/a", b"secret macro name").unwrap();
        assert!(!sealed.windows(6).any(|w| w == b"secret"));
        assert_eq!(
            open(&key, "stats/a", &sealed).unwrap(),
            b"secret macro name"
        );
        assert!(open(&new_key(), "stats/a", &sealed).is_err());
        assert!(open(&key, "stats/b", &sealed).is_err());
        assert!(open(&key, "stats/a", b"MIS1").is_err());
    }

    #[test]
    fn a_statistics_key_is_not_a_team_invite() {
        let key = new_key();
        let code = to_code(STATS_CODE, &key);
        assert_eq!(from_code(STATS_CODE, &format!(" {code}\n")).unwrap(), key);
        assert!(from_code(TEAM_CODE, &code).is_err());
    }
}
