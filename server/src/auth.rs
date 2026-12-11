use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::SysRng, TryRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;

pub const DEFAULT_SESSION_TTL_SECS: i64 = 86_400; // 24 horas
pub const DEFAULT_INVITE_TTL_SECS: i64 = 3_600; // 1 hora
pub const MAX_INVITE_TTL_SECS: i64 = 604_800; // 7 días
pub const MAX_INVITE_USES: u32 = 50;
pub const MIN_HOST_CREDENTIAL_LEN: usize = 4;

const RATE_LIMIT_WINDOW_SECS: u64 = 60;
const RATE_LIMIT_MAX_FAILURES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionRole {
    Dm,
    Player,
}

impl SessionRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            SessionRole::Dm => "dm",
            SessionRole::Player => "player",
        }
    }

    pub fn from_db_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dm" => Some(SessionRole::Dm),
            "player" => Some(SessionRole::Player),
            _ => None,
        }
    }

    pub fn is_dm(&self) -> bool {
        matches!(self, SessionRole::Dm)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionIdentity {
    pub session_id: String,
    pub room_id: String,
    pub player_id: String,
    pub player_name: String,
    pub role: SessionRole,
    pub authenticated: bool,
    pub created_at: i64,
    pub expires_at: i64,
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Genera un token aleatorio criptográfico URL-safe sin relleno.
pub fn generate_random_token(num_bytes: usize) -> Result<String, String> {
    let mut buf = vec![0u8; num_bytes.max(16)];
    let mut sys_rng = SysRng;
    sys_rng
        .try_fill_bytes(&mut buf)
        .map_err(|e| format!("Error generando entropía del sistema: {}", e))?;
    Ok(URL_SAFE_NO_PAD.encode(&buf))
}

/// Genera una credencial inicial de anfitrión con prefijo identificador no secreto.
pub fn generate_host_credential() -> Result<String, String> {
    let raw = generate_random_token(24)?;
    Ok(format!("dm_{}", raw))
}

/// Genera un código de invitación URL-safe de 24 bytes (192 bits de entropía).
pub fn generate_invite_code() -> Result<String, String> {
    let raw = generate_random_token(24)?;
    Ok(format!("inv_{}", raw))
}

/// Genera un token de sesión opaco de 32 bytes (256 bits de entropía).
pub fn generate_session_token() -> Result<String, String> {
    let raw = generate_random_token(32)?;
    Ok(format!("vtt_{}", raw))
}

/// Calcula el hash SHA-256 en hexadecimal para tokens e invitaciones de alta entropía.
pub fn hash_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.trim().as_bytes());
    let digest = hasher.finalize();
    hex_encode(&digest)
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Comparación en tiempo constante para digests o valores de longitud fija.
pub fn constant_time_eq_str(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

/// Deriva un hash Argon2id con sal criptográfica aleatoria de 16 bytes.
pub fn hash_host_credential(secret: &str) -> Result<String, String> {
    let trimmed = secret.trim();
    if trimmed.len() < MIN_HOST_CREDENTIAL_LEN {
        return Err(format!(
            "La credencial de anfitrión debe tener al menos {} caracteres.",
            MIN_HOST_CREDENTIAL_LEN
        ));
    }
    hash_host_credential_raw(trimmed)
}

/// Solo para migración de secretos heredados ya guardados en la base de datos.
pub fn hash_host_credential_for_migration(secret: &str) -> Result<String, String> {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return Err("Secreto heredado vacío.".to_string());
    }
    hash_host_credential_raw(trimmed)
}

fn hash_host_credential_raw(trimmed: &str) -> Result<String, String> {
    let mut salt_bytes = [0u8; 16];
    let mut sys_rng = SysRng;
    sys_rng
        .try_fill_bytes(&mut salt_bytes)
        .map_err(|e| format!("Error generando sal Argon2: {}", e))?;
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|e| format!("Error codificando sal Argon2: {}", e))?;
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(trimmed.as_bytes(), &salt)
        .map_err(|e| format!("Error hasheando credencial de anfitrión: {}", e))?;
    Ok(hash.to_string())
}

/// Verifica una credencial contra su hash Argon2id almacenado.
pub fn verify_host_credential(provided: &str, stored_hash: &str) -> bool {
    let trimmed = provided.trim();
    let hash_str = stored_hash.trim();
    if trimmed.is_empty() || hash_str.is_empty() {
        return false;
    }
    let Ok(parsed) = PasswordHash::new(hash_str) else {
        return false;
    };
    Argon2::default()
        .verify_password(trimmed.as_bytes(), &parsed)
        .is_ok()
}

/// Normaliza un nombre de jugador visible para evitar vacíos o caracteres de control.
pub fn sanitize_display_name(raw: Option<&str>, fallback: &str) -> String {
    let candidate = raw
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>();
    let trimmed = candidate.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Limitador simple por ventana deslizante para frenar ataques de fuerza bruta y enumeración.
pub struct AuthRateLimiter {
    window_secs: u64,
    max_failures: usize,
    attempts: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl Default for AuthRateLimiter {
    fn default() -> Self {
        Self::new(RATE_LIMIT_WINDOW_SECS, RATE_LIMIT_MAX_FAILURES)
    }
}

impl AuthRateLimiter {
    pub fn new(window_secs: u64, max_failures: usize) -> Self {
        Self {
            window_secs: window_secs.max(1),
            max_failures: max_failures.max(1),
            attempts: Mutex::new(HashMap::new()),
        }
    }

    pub fn is_limited(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut map = self.attempts.lock().unwrap();
        let Some(queue) = map.get_mut(key) else {
            return false;
        };
        while let Some(&front) = queue.front() {
            if now.duration_since(front).as_secs() >= self.window_secs {
                queue.pop_front();
            } else {
                break;
            }
        }
        if queue.is_empty() {
            map.remove(key);
            return false;
        }
        queue.len() >= self.max_failures
    }

    pub fn record_failure(&self, key: &str) {
        let now = Instant::now();
        let mut map = self.attempts.lock().unwrap();
        let queue = map.entry(key.to_string()).or_default();
        while let Some(&front) = queue.front() {
            if now.duration_since(front).as_secs() >= self.window_secs {
                queue.pop_front();
            } else {
                break;
            }
        }
        queue.push_back(now);
    }

    pub fn reset(&self, key: &str) {
        let mut map = self.attempts.lock().unwrap();
        map.remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_high_entropy_unique_tokens_and_hashes() {
        let t1 = generate_session_token().unwrap();
        let t2 = generate_session_token().unwrap();
        assert_ne!(t1, t2);
        assert!(t1.starts_with("vtt_"));
        assert!(t1.len() >= 44);
        assert_eq!(hash_token(&t1).len(), 64);
        assert_ne!(hash_token(&t1), t1);
        assert!(constant_time_eq_str(&hash_token(&t1), &hash_token(&t1)));
    }

    #[test]
    fn argon2_host_credential_hashes_and_verifies_safely() {
        let secret = "ClaveSecretaMesa99";
        let hash = hash_host_credential(secret).unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains(secret));
        assert!(verify_host_credential(secret, &hash));
        assert!(!verify_host_credential("otra-clave", &hash));
        assert!(!verify_host_credential("", &hash));
        assert!(!verify_host_credential(secret, ""));
    }

    #[test]
    fn rate_limiter_blocks_after_threshold_and_resets() {
        let limiter = AuthRateLimiter::new(60, 3);
        let key = "127.0.0.1:mesa-1";
        assert!(!limiter.is_limited(key));
        limiter.record_failure(key);
        limiter.record_failure(key);
        assert!(!limiter.is_limited(key));
        limiter.record_failure(key);
        assert!(limiter.is_limited(key));
        limiter.reset(key);
        assert!(!limiter.is_limited(key));
    }
}
