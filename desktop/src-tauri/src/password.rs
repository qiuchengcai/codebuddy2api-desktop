//! 与后端 `src/password_hashing.py` 一致的 PBKDF2-SHA256 密码哈希。
//! 格式：pbkdf2_sha256$600000$<salt_b64url_nopad>$<digest_b64url_nopad>
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use sha2::Sha256;

const ITERATIONS: u32 = 600_000;

pub fn hash_password(password: &str) -> String {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let mut digest = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, ITERATIONS, &mut digest);
    format!(
        "pbkdf2_sha256${}${}${}",
        ITERATIONS,
        URL_SAFE_NO_PAD.encode(salt),
        URL_SAFE_NO_PAD.encode(digest)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_format_matches_backend() {
        let hash = hash_password("test-password-123");
        let parts: Vec<&str> = hash.split('$').collect();
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[0], "pbkdf2_sha256");
        assert_eq!(parts[1], "600000");
        assert!(!parts[2].contains('='));
        assert!(!parts[3].contains('='));
        // 16 字节盐 → unpadded base64url 长度 22；32 字节摘要 → 43
        assert_eq!(parts[2].len(), 22);
        assert_eq!(parts[3].len(), 43);
    }
}
