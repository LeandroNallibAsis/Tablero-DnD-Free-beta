use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::SysRng, TryRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;

pub const DEFAULT_SESSION_TTL_SECS: i64 = 86_400; // 24 horas
pub const DEFAULT_INVITE_TTL_SECS: i64 = 3_600; // 1 hora
pub const MAX_INVITE_TTL_SECS: i64 = 604_800; // 7 días
pub const MAX_INVITE_USES: u32 = 50;
pub const MIN_HOST_CREDENTIAL_LEN: usize = 12;
pub const MAX_HOST_CREDENTIAL_LEN: usize = 128;

pub const RATE_LIMIT_WINDOW_SECS: u64 = 60;
pub const RATE_LIMIT_MAX_FAILURES: usize = 10;
pub const RATE_LIMIT_MAX_ENTRIES: usize = 1_024;
pub const RATE_LIMIT_OVERFLOW_BUCKETS: usize = 256;
const RATE_LIMIT_SWEEP_EVERY_OPS: usize = 64;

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

/// Valida la política mínima de longitud, complejidad y diversidad para credenciales manuales nuevas de DM.
pub fn validate_manual_host_credential(secret: &str) -> Result<(), String> {
    let trimmed = secret.trim();
    let char_count = trimmed.chars().count();
    if char_count < MIN_HOST_CREDENTIAL_LEN {
        return Err(format!(
            "La credencial de anfitrión debe tener al menos {} caracteres.",
            MIN_HOST_CREDENTIAL_LEN
        ));
    }
    if char_count > MAX_HOST_CREDENTIAL_LEN {
        return Err(format!(
            "La credencial de anfitrión no puede superar {} caracteres.",
            MAX_HOST_CREDENTIAL_LEN
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("La credencial de anfitrión no puede contener caracteres de control.".to_string());
    }

    let has_lower = trimmed.chars().any(|c| c.is_lowercase());
    let has_upper = trimmed.chars().any(|c| c.is_uppercase());
    let has_digit = trimmed.chars().any(|c| c.is_numeric());
    let has_symbol = trimmed.chars().any(|c| !c.is_alphanumeric());
    let class_count = [has_lower, has_upper, has_digit, has_symbol]
        .into_iter()
        .filter(|&present| present)
        .count();
    let unique_chars = trimmed.chars().collect::<HashSet<char>>().len();

    if unique_chars < 6 {
        return Err(
            "La credencial de anfitrión debe incluir al menos 6 caracteres distintos.".to_string(),
        );
    }

    let required_classes = if char_count >= 16 { 2 } else { 3 };
    if class_count < required_classes {
        return Err(
            "La credencial de anfitrión es demasiado débil: combina mayúsculas, minúsculas, números o símbolos (o usa una frase larga de 16+ caracteres con al menos 2 tipos).".to_string(),
        );
    }

    Ok(())
}

/// Deriva un hash Argon2id con sal criptográfica aleatoria de 16 bytes para credenciales nuevas o rotadas.
pub fn hash_host_credential(secret: &str) -> Result<String, String> {
    let trimmed = secret.trim();
    validate_manual_host_credential(trimmed)?;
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

/// Verifica si una cadena corresponde a un hash Argon2id sintácticamente válido.
pub fn is_valid_host_credential_hash(stored_hash: &str) -> bool {
    let trimmed = stored_hash.trim();
    trimmed.starts_with("$argon2id$") && PasswordHash::new(trimmed).is_ok()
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

struct RateLimitState {
    attempts: HashMap<[u8; 32], VecDeque<Instant>>,
    /// Cubos deterministas de desbordamiento particionados por hash; cada cubo queda acotado a `max_failures`.
    overflow: Vec<VecDeque<([u8; 32], Instant)>>,
    last_sweep: Instant,
    ops_since_sweep: usize,
}

/// Limitador acotado por ventana deslizante para frenar fuerza bruta y enumeración sin crecimiento ilimitado de memoria.
///
/// Capacidad y comportamiento ante saturación:
/// - Mantiene hasta `max_entries` claves individuales exactas (por defecto `1_024`).
/// - Cuando todas las ranuras activas están ocupadas con entradas vigentes, nunca expulsa claves protegidas ni amplía el mapa:
///   enruta los fallos adicionales a `overflow_buckets` cubos deterministas (por defecto `256`) indexados por hash de clave.
/// - Cada cubo de desbordamiento está acotado a `max_failures` marcas temporales, lo que limita la memoria total de desbordamiento
///   a `overflow_buckets * max_failures` entradas y aplica bloqueo fail-closed por cubo sin provocar un bloqueo global inmediato
///   sobre claves no relacionadas en otros cubos.
pub struct AuthRateLimiter {
    window_secs: u64,
    max_failures: usize,
    max_entries: usize,
    overflow_buckets: usize,
    state: Mutex<RateLimitState>,
}

impl Default for AuthRateLimiter {
    fn default() -> Self {
        Self::with_capacity_and_overflow_buckets(
            RATE_LIMIT_WINDOW_SECS,
            RATE_LIMIT_MAX_FAILURES,
            RATE_LIMIT_MAX_ENTRIES,
            RATE_LIMIT_OVERFLOW_BUCKETS,
        )
    }
}

impl AuthRateLimiter {
    pub fn new(window_secs: u64, max_failures: usize) -> Self {
        Self::with_capacity(window_secs, max_failures, RATE_LIMIT_MAX_ENTRIES)
    }

    pub fn with_capacity(window_secs: u64, max_failures: usize, max_entries: usize) -> Self {
        Self::with_capacity_and_overflow_buckets(
            window_secs,
            max_failures,
            max_entries,
            RATE_LIMIT_OVERFLOW_BUCKETS,
        )
    }

    pub fn with_capacity_and_overflow_buckets(
        window_secs: u64,
        max_failures: usize,
        max_entries: usize,
        overflow_buckets: usize,
    ) -> Self {
        let buckets = overflow_buckets.max(1);
        Self {
            window_secs: window_secs.max(1),
            max_failures: max_failures.max(1),
            max_entries: max_entries.max(1),
            overflow_buckets: buckets,
            state: Mutex::new(RateLimitState {
                attempts: HashMap::new(),
                overflow: vec![VecDeque::new(); buckets],
                last_sweep: Instant::now(),
                ops_since_sweep: 0,
            }),
        }
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub fn overflow_buckets(&self) -> usize {
        self.overflow_buckets
    }

    pub fn entry_count(&self) -> usize {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.attempts.len()
    }

    #[cfg(test)]
    pub(crate) fn overflow_count(&self) -> usize {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.overflow.iter().map(|bucket| bucket.len()).sum()
    }

    #[cfg(test)]
    pub(crate) fn overflow_bucket_count_for(&self, key: &str) -> usize {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let hashed = Self::hash_key(key);
        let idx = Self::overflow_bucket_index(&hashed, state.overflow.len());
        state.overflow[idx].len()
    }

    fn hash_key(key: &str) -> [u8; 32] {
        let digest = Sha256::digest(key.as_bytes());
        digest.into()
    }

    fn overflow_bucket_index(hashed_key: &[u8; 32], bucket_count: usize) -> usize {
        let raw = u16::from_be_bytes([hashed_key[0], hashed_key[1]]) as usize;
        raw % bucket_count.max(1)
    }

    fn prune_queue(queue: &mut VecDeque<Instant>, now: Instant, window: Duration) {
        while let Some(&front) = queue.front() {
            if now.saturating_duration_since(front) >= window {
                queue.pop_front();
            } else {
                break;
            }
        }
    }

    fn prune_overflow_queue(
        queue: &mut VecDeque<([u8; 32], Instant)>,
        now: Instant,
        window: Duration,
    ) {
        while let Some(&(_, front_ts)) = queue.front() {
            if now.saturating_duration_since(front_ts) >= window {
                queue.pop_front();
            } else {
                break;
            }
        }
    }

    fn prune_expired(&self, state: &mut RateLimitState, now: Instant) {
        let window = Duration::from_secs(self.window_secs);
        state.attempts.retain(|_, queue| {
            Self::prune_queue(queue, now, window);
            !queue.is_empty()
        });
        for bucket in &mut state.overflow {
            Self::prune_overflow_queue(bucket, now, window);
        }
        state.last_sweep = now;
        state.ops_since_sweep = 0;
    }

    fn maybe_sweep(&self, state: &mut RateLimitState, now: Instant) {
        state.ops_since_sweep = state.ops_since_sweep.saturating_add(1);
        let sweep_age_secs = (self.window_secs / 2).max(1);
        if state.ops_since_sweep >= RATE_LIMIT_SWEEP_EVERY_OPS
            || now.saturating_duration_since(state.last_sweep).as_secs() >= sweep_age_secs
        {
            self.prune_expired(state, now);
        }
    }

    pub fn is_limited(&self, key: &str) -> bool {
        self.is_limited_at(key, Instant::now())
    }

    pub(crate) fn is_limited_at(&self, key: &str, now: Instant) -> bool {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.maybe_sweep(&mut state, now);

        let window = Duration::from_secs(self.window_secs);
        let hashed_key = Self::hash_key(key);

        if let Some(queue) = state.attempts.get_mut(&hashed_key) {
            Self::prune_queue(queue, now, window);
            if !queue.is_empty() {
                return queue.len() >= self.max_failures;
            }
            state.attempts.remove(&hashed_key);
        }

        if state.attempts.len() >= self.max_entries {
            self.prune_expired(&mut state, now);
        }

        // Consultar siempre el cubo de desbordamiento aunque exista espacio libre en `attempts`,
        // para que una clave bloqueada en overflow no recupere intentos al liberarse otra ranura.
        let idx = Self::overflow_bucket_index(&hashed_key, state.overflow.len());
        let bucket = &mut state.overflow[idx];
        Self::prune_overflow_queue(bucket, now, window);
        bucket.len() >= self.max_failures
    }

    pub fn record_failure(&self, key: &str) {
        self.record_failure_at(key, Instant::now());
    }

    pub(crate) fn record_failure_at(&self, key: &str, now: Instant) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.maybe_sweep(&mut state, now);

        let window = Duration::from_secs(self.window_secs);
        let hashed_key = Self::hash_key(key);

        if let Some(queue) = state.attempts.get_mut(&hashed_key) {
            Self::prune_queue(queue, now, window);
            queue.push_back(now);
            while queue.len() > self.max_failures {
                queue.pop_front();
            }
            return;
        }

        if state.attempts.len() >= self.max_entries {
            self.prune_expired(&mut state, now);
        }

        let idx = Self::overflow_bucket_index(&hashed_key, state.overflow.len());
        if state.attempts.len() < self.max_entries {
            // Al incorporar una clave al mapa principal, transferir su historial vigente en overflow
            // en orden cronológico sin duplicar ni perder fallos previos.
            let bucket = &mut state.overflow[idx];
            Self::prune_overflow_queue(bucket, now, window);

            let mut queue = VecDeque::with_capacity(1);
            for &(entry_hash, ts) in bucket.iter() {
                if entry_hash == hashed_key {
                    queue.push_back(ts);
                }
            }
            bucket.retain(|(entry_hash, _)| *entry_hash != hashed_key);

            queue.push_back(now);
            while queue.len() > self.max_failures {
                queue.pop_front();
            }
            state.attempts.insert(hashed_key, queue);
        } else {
            // Bajo saturación de claves activas, nunca expulsamos entradas protegidas ni ampliamos el mapa:
            // enrutamos al cubo determinista particionado por hash y acotado a `max_failures`.
            let bucket = &mut state.overflow[idx];
            Self::prune_overflow_queue(bucket, now, window);
            bucket.push_back((hashed_key, now));
            while bucket.len() > self.max_failures {
                bucket.pop_front();
            }
        }
    }

    pub fn reset(&self, key: &str) {
        self.reset_at(key, Instant::now());
    }

    pub(crate) fn reset_at(&self, key: &str, now: Instant) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.maybe_sweep(&mut state, now);
        let hashed_key = Self::hash_key(key);
        state.attempts.remove(&hashed_key);
        let idx = Self::overflow_bucket_index(&hashed_key, state.overflow.len());
        state.overflow[idx].retain(|(entry_hash, _)| *entry_hash != hashed_key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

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
    fn host_credential_policy_rejects_short_and_weak_credentials() {
        // Longitud inferior al mínimo (12)
        assert!(hash_host_credential("").is_err());
        assert!(hash_host_credential("1234").is_err());
        assert!(hash_host_credential("Abc123!@#").is_err());
        assert!(hash_host_credential("ClaveCorta1").is_err()); // 11 chars

        // Baja complejidad / entropía aun superando 12 chars
        assert!(hash_host_credential("aaaaaaaaaaaa").is_err());
        assert!(hash_host_credential("123456789012").is_err());
        assert!(hash_host_credential("solominusculas").is_err());
        assert!(hash_host_credential("aaaaaaaaaa1!").is_err()); // solo 3 caracteres distintos
        assert!(hash_host_credential("Abc123\nDef456").is_err()); // carácter de control
    }

    #[test]
    fn host_credential_policy_accepts_strong_manual_and_generated_credentials() {
        let valid_manual = [
            "TableroDnD26",         // 12 chars, 3 clases (mayús + minús + dígito)
            "secreto-beta-99",      // 15 chars, 3 clases (minús + símbolo + dígito)
            "frase larga mesa 2026", // 21 chars, 2+ clases (minús + símbolo/espacio + dígito)
        ];
        for cred in valid_manual {
            let hash = hash_host_credential(cred).expect("credencial válida debe aceptarse");
            assert!(hash.starts_with("$argon2id$"));
            assert!(!hash.contains(cred));
            assert!(verify_host_credential(cred, &hash));
        }

        // Credenciales autogeneradas siempre cumplen la política y se guardan como Argon2id
        for _ in 0..10 {
            let generated = generate_host_credential().unwrap();
            assert!(generated.starts_with("dm_"));
            let hash = hash_host_credential(&generated).unwrap();
            assert!(hash.starts_with("$argon2id$"));
            assert!(!hash.contains(&generated));
            assert!(verify_host_credential(&generated, &hash));
        }
    }

    #[test]
    fn legacy_short_host_credentials_still_migrate_and_authenticate() {
        for legacy in ["pin123", "1234", "dm01"] {
            assert!(hash_host_credential(legacy).is_err());
            let migrated_hash = hash_host_credential_for_migration(legacy).unwrap();
            assert!(migrated_hash.starts_with("$argon2id$"));
            assert!(!migrated_hash.contains(legacy));
            assert!(verify_host_credential(legacy, &migrated_hash));
            assert!(!verify_host_credential("otro-secreto", &migrated_hash));
        }
    }

    #[test]
    fn rate_limiter_blocks_after_threshold_and_resets() {
        let limiter = AuthRateLimiter::new(60, 3);
        let key = "127.0.0.1:mesa-1";
        assert!(!limiter.is_limited(key));
        limiter.record_failure(key);
        limiter.record_failure(key);
        assert!(!limiter.is_limited(key));
        assert_eq!(limiter.entry_count(), 1);
        limiter.record_failure(key);
        assert!(limiter.is_limited(key));
        limiter.reset(key);
        assert!(!limiter.is_limited(key));
        assert_eq!(limiter.entry_count(), 0);
    }

    #[test]
    fn rate_limiter_cleans_expired_entries_globally() {
        let limiter = AuthRateLimiter::with_capacity(60, 3, 100);
        let base = Instant::now();

        for i in 0..40 {
            limiter.record_failure_at(&format!("10.0.0.1:sala-exp-{}", i), base);
        }
        assert_eq!(limiter.entry_count(), 40);

        // Avanzar pasado el vencimiento (60s) y ejecutar una operación sobre otra clave:
        // el barrido global debe eliminar todas las entradas vencidas.
        let after_window = base + Duration::from_secs(61);
        assert!(!limiter.is_limited_at("10.0.0.1:sala-nueva", after_window));
        assert_eq!(limiter.entry_count(), 0);
        assert_eq!(limiter.overflow_count(), 0);
    }

    #[test]
    fn rate_limiter_bounds_memory_under_thousands_of_room_ids() {
        let max_entries = 128;
        let overflow_buckets = 64;
        let max_failures = 5;
        let limiter = AuthRateLimiter::with_capacity_and_overflow_buckets(
            60,
            max_failures,
            max_entries,
            overflow_buckets,
        );
        let base = Instant::now();

        for i in 0..5_000 {
            let key = format!("attacker:room-{}-{}", i, "x".repeat(64));
            limiter.record_failure_at(&key, base);
            assert!(
                limiter.entry_count() <= limiter.max_entries(),
                "el mapa superó el máximo global ({} > {})",
                limiter.entry_count(),
                limiter.max_entries()
            );
            assert!(
                limiter.overflow_count() <= limiter.overflow_buckets() * max_failures,
                "el overflow superó el máximo acotado ({} > {})",
                limiter.overflow_count(),
                limiter.overflow_buckets() * max_failures
            );
        }

        assert_eq!(limiter.entry_count(), max_entries);
        assert!(limiter.overflow_count() <= overflow_buckets * max_failures);
    }

    #[test]
    fn rate_limiter_at_capacity_preserves_blocked_keys_and_isolates_unknown_buckets() {
        let overflow_buckets = 64;
        let limiter =
            AuthRateLimiter::with_capacity_and_overflow_buckets(60, 3, 2, overflow_buckets);
        let base = Instant::now();

        // Ocupar las 2 ranuras activas, dejando room-a bloqueada y room-b permitida
        for _ in 0..3 {
            limiter.record_failure_at("ip1:room-a", base);
        }
        limiter.record_failure_at("ip1:room-b", base);
        assert_eq!(limiter.entry_count(), 2);
        assert!(limiter.is_limited_at("ip1:room-a", base));
        assert!(!limiter.is_limited_at("ip1:room-b", base));

        // Elegir dos claves desconocidas que caigan en cubos distintos
        let target_key = "ip1:room-overflow-target";
        let target_bucket = AuthRateLimiter::overflow_bucket_index(
            &AuthRateLimiter::hash_key(target_key),
            overflow_buckets,
        );
        let isolated_key = (0..1_000)
            .map(|i| format!("ip1:room-isolated-{}", i))
            .find(|cand| {
                AuthRateLimiter::overflow_bucket_index(
                    &AuthRateLimiter::hash_key(cand),
                    overflow_buckets,
                ) != target_bucket
            })
            .expect("debe existir otra clave en distinto cubo");

        // Saturar únicamente el cubo de target_key: debe bloquear ese cubo, no room-b ni isolated_key
        limiter.record_failure_at(target_key, base);
        limiter.record_failure_at(target_key, base);
        assert!(!limiter.is_limited_at(target_key, base));
        limiter.record_failure_at(target_key, base);

        assert_eq!(limiter.entry_count(), 2);
        assert!(limiter.is_limited_at("ip1:room-a", base));
        assert!(!limiter.is_limited_at("ip1:room-b", base));
        assert!(limiter.is_limited_at(target_key, base));
        assert!(!limiter.is_limited_at(&isolated_key, base));

        // Tras vencer la ventana, todas las entradas activas y todos los cubos se purgan
        let after = base + Duration::from_secs(61);
        assert!(!limiter.is_limited_at("ip1:room-a", after));
        assert!(!limiter.is_limited_at(target_key, after));
        assert_eq!(limiter.entry_count(), 0);
        assert_eq!(limiter.overflow_count(), 0);
    }

    #[test]
    fn rate_limiter_reset_in_overflow_only_clears_matching_key() {
        // 1 ranura activa y 1 único cubo compartido para forzar colisión en desbordamiento
        let limiter = AuthRateLimiter::with_capacity_and_overflow_buckets(60, 4, 1, 1);
        let base = Instant::now();

        limiter.record_failure_at("active:room-0", base);
        assert_eq!(limiter.entry_count(), 1);

        limiter.record_failure_at("overflow:room-1", base);
        limiter.record_failure_at("overflow:room-1", base);
        limiter.record_failure_at("overflow:room-2", base);
        limiter.record_failure_at("overflow:room-2", base);
        assert_eq!(limiter.overflow_bucket_count_for("overflow:room-1"), 4);
        assert!(limiter.is_limited_at("overflow:room-1", base));

        // Resetear room-1 elimina solo sus 2 fallos y conserva los 2 de room-2
        limiter.reset_at("overflow:room-1", base);
        assert_eq!(limiter.overflow_bucket_count_for("overflow:room-2"), 2);
        assert!(!limiter.is_limited_at("overflow:room-1", base));
    }

    #[test]
    fn rate_limiter_is_safe_under_concurrent_access() {
        let max_entries = 64;
        let overflow_buckets = 32;
        let max_failures = 4;
        let limiter = Arc::new(AuthRateLimiter::with_capacity_and_overflow_buckets(
            60,
            max_failures,
            max_entries,
            overflow_buckets,
        ));
        let mut handles = Vec::new();

        for t in 0..8 {
            let lim = Arc::clone(&limiter);
            handles.push(thread::spawn(move || {
                for i in 0..300 {
                    let key = format!("thread-{}:room-{}", t, i);
                    lim.record_failure(&key);
                    let _ = lim.is_limited(&key);
                    if i % 50 == 0 {
                        lim.reset(&key);
                    }
                    assert!(lim.entry_count() <= lim.max_entries());
                    assert!(lim.overflow_count() <= lim.overflow_buckets() * max_failures);
                }
            }));
        }

        for h in handles {
            h.join().expect("ningún hilo debe fallar por pánico o deadlock");
        }
        assert!(limiter.entry_count() <= limiter.max_entries());
        assert!(limiter.overflow_count() <= limiter.overflow_buckets() * max_failures);
    }

    #[test]
    fn rate_limiter_preserves_overflow_block_after_active_slot_is_freed() {
        let limiter = AuthRateLimiter::with_capacity_and_overflow_buckets(60, 3, 2, 64);
        let base = Instant::now();

        // 1. Saturar el mapa principal (max_entries = 2)
        limiter.record_failure_at("ip:room-active-1", base);
        limiter.record_failure_at("ip:room-active-2", base);
        assert_eq!(limiter.entry_count(), 2);

        // 2. Registrar suficientes fallos para una clave desconocida hasta bloquearla en overflow
        for _ in 0..3 {
            limiter.record_failure_at("ip:room-overflow", base);
        }
        assert_eq!(limiter.entry_count(), 2);
        assert!(limiter.is_limited_at("ip:room-overflow", base));

        // 3. Liberar una entrada del mapa principal mediante reset() de otra clave
        limiter.reset_at("ip:room-active-2", base);
        assert_eq!(limiter.entry_count(), 1);

        // 4. La clave bloqueada en overflow DEBE seguir bloqueada aunque haya espacio libre en attempts
        assert!(limiter.is_limited_at("ip:room-overflow", base));

        // 5. reset() de la propia clave sí permite recuperar el acceso
        limiter.reset_at("ip:room-overflow", base);
        assert!(!limiter.is_limited_at("ip:room-overflow", base));
        assert_eq!(limiter.overflow_bucket_count_for("ip:room-overflow"), 0);

        // 6. Repetir bloqueo en overflow + liberación de ranura y verificar recuperación al expirar la ventana
        limiter.record_failure_at("ip:room-active-2", base);
        assert_eq!(limiter.entry_count(), 2);
        for _ in 0..3 {
            limiter.record_failure_at("ip:room-overflow", base);
        }
        assert!(limiter.is_limited_at("ip:room-overflow", base));
        limiter.reset_at("ip:room-active-2", base);
        assert!(limiter.is_limited_at("ip:room-overflow", base));

        let after_window = base + Duration::from_secs(61);
        assert!(!limiter.is_limited_at("ip:room-overflow", after_window));
        assert_eq!(limiter.entry_count(), 0);
        assert_eq!(limiter.overflow_count(), 0);
    }

    #[test]
    fn rate_limiter_transfers_overflow_history_on_promotion_without_duplication() {
        let limiter = AuthRateLimiter::with_capacity_and_overflow_buckets(60, 3, 2, 64);
        let base = Instant::now();

        // Saturar mapa principal y registrar 2 fallos en overflow (aún < max_failures = 3)
        limiter.record_failure_at("ip:slot-1", base);
        limiter.record_failure_at("ip:slot-2", base);
        limiter.record_failure_at("ip:room-partial", base);
        limiter.record_failure_at("ip:room-partial", base);
        assert!(!limiter.is_limited_at("ip:room-partial", base));
        assert_eq!(limiter.overflow_bucket_count_for("ip:room-partial"), 2);

        // Liberar slot-2 y registrar el tercer fallo de room-partial: debe promoverse transfiriendo los 2 previos
        limiter.reset_at("ip:slot-2", base);
        limiter.record_failure_at("ip:room-partial", base);

        assert_eq!(limiter.entry_count(), 2);
        assert_eq!(limiter.overflow_bucket_count_for("ip:room-partial"), 0);
        assert!(limiter.is_limited_at("ip:room-partial", base));

        // Resetear room-partial limpia sus intentos promovidos y vuelve a permitir
        limiter.reset_at("ip:room-partial", base);
        assert!(!limiter.is_limited_at("ip:room-partial", base));
        assert_eq!(limiter.entry_count(), 1);
    }
}
