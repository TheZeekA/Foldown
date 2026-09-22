# Licensing and Trial Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn Foldown into paid software with a 14-day offline trial and perpetual, offline-verified licence keys.

**Architecture:** A new `licensing` module in the Rust backend resolves a `LicenseState` at startup from three tamper-resistant local trial markers plus any stored licence key. Keys are Ed25519-signed payloads verified against a public key compiled into the binary; no network call is ever made. Enforcement lives in the command layer via `LicenseGate::require_active()`, mirroring the existing `ActiveWorkspace::require` pattern, so the React lock screen is presentation only.

**Tech Stack:** Rust, Tauri 2, `ed25519-dalek` 2, `winreg` 0.52, Windows Credential Manager (existing DPAPI wiring), React 19, zustand, vitest.

**Spec:** `docs/superpowers/specs/2026-09-23-licensing-and-trial-design.md`

## Global Constraints

- Windows-only. All markers use Windows APIs; no cross-platform fallback is required.
- The application makes **no network request for licensing**, at any point, ever.
- The Ed25519 **private key must never** appear in this repository, in a build artifact, or in committed configuration. Only the 32-byte public key is compiled in.
- Rust edition 2021. The existing error type is `AppError` / `AppResult<T>` from `src-tauri/src/error.rs`.
- Frontend tests run under vitest with `environment: "node"` and `include: ["src/**/*.test.ts"]`. **Only `.test.ts` files execute** — there is no `@testing-library/react` and no jsdom. Test pure functions in `.ts` modules; do not write component-rendering tests.
- User-facing copy uses the British spelling **"licence"** for the noun and **"license"** only as a verb. Rust and TypeScript identifiers use `license`, matching `LicenseState`.
- Trial length is exactly **14 days**. Active while elapsed whole days `< 14`; `days_remaining = 14 - elapsed_days`.
- Clock-rollback tolerance is exactly **24 hours** (86400 seconds).
- Commit after every task. Run `cargo test` from `src-tauri/` and `npm test` from the repo root.

---

### Task 1: Crockford base32 codec

**Files:**
- Create: `src-tauri/src/licensing/base32.rs`
- Create: `src-tauri/src/licensing/mod.rs`
- Modify: `src-tauri/src/lib.rs:1-11`

**Interfaces:**
- Consumes: nothing.
- Produces: `pub fn encode(bytes: &[u8]) -> String` and `pub fn decode(text: &str) -> Option<Vec<u8>>` in `licensing::base32`. `decode` ignores hyphens, whitespace, and case, and maps the ambiguous characters `I`/`L` to `1` and `O` to `0`.

- [ ] **Step 1: Write the failing test**

Create `src-tauri/src/licensing/base32.rs` containing only the test module for now:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_arbitrary_bytes() {
        let cases: [&[u8]; 5] = [b"", b"f", b"fo", b"foob", b"foobar"];
        for case in cases {
            let encoded = encode(case);
            assert_eq!(decode(&encoded).as_deref(), Some(case), "failed for {case:?}");
        }
    }

    #[test]
    fn uses_only_crockford_alphabet_characters() {
        let encoded = encode(&[0xFF, 0x00, 0xAB, 0x3C, 0x91]);
        assert!(encoded.chars().all(|c| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(c)));
    }

    #[test]
    fn decode_is_forgiving_about_formatting_and_ambiguous_characters() {
        let encoded = encode(b"foobar");
        let mangled = format!("{}-{}", &encoded[..3], &encoded[3..]).to_lowercase();
        assert_eq!(decode(&mangled).as_deref(), Some(&b"foobar"[..]));
        assert_eq!(decode("I0"), decode("10"));
        assert_eq!(decode("L0"), decode("10"));
        assert_eq!(decode("1O"), decode("10"));
    }

    #[test]
    fn decode_rejects_characters_outside_the_alphabet() {
        assert_eq!(decode("U"), None);
        assert_eq!(decode("!!"), None);
    }
}
```

Create `src-tauri/src/licensing/mod.rs` with a single line:

```rust
pub mod base32;
```

Add `mod licensing;` to `src-tauri/src/lib.rs`, in alphabetical position between `mod knowledge;` and `mod native;`.

- [ ] **Step 2: Run test to verify it fails**

Run: `cd src-tauri && cargo test licensing::base32`
Expected: FAIL — compile error, `cannot find function 'encode' in this scope`.

- [ ] **Step 3: Write minimal implementation**

Prepend to `src-tauri/src/licensing/base32.rs`, above the test module:

```rust
//! Crockford base32 — chosen over RFC4648 because licence keys get read off a
//! screen and typed by hand, and Crockford drops the characters people confuse
//! (I, L, O, U) from the alphabet while still accepting them on input.

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u16 = 0;
    let mut bits: u8 = 0;
    for &byte in bytes {
        buffer = (buffer << 8) | byte as u16;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let index = ((buffer >> bits) & 0b1_1111) as usize;
            out.push(ALPHABET[index] as char);
        }
    }
    if bits > 0 {
        let index = ((buffer << (5 - bits)) & 0b1_1111) as usize;
        out.push(ALPHABET[index] as char);
    }
    out
}

fn value_of(c: char) -> Option<u8> {
    let c = match c.to_ascii_uppercase() {
        'I' | 'L' => '1',
        'O' => '0',
        other => other,
    };
    ALPHABET.iter().position(|&a| a as char == c).map(|p| p as u8)
}

pub fn decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer: u16 = 0;
    let mut bits: u8 = 0;
    for c in text.chars() {
        if c == '-' || c.is_whitespace() {
            continue;
        }
        buffer = (buffer << 5) | value_of(c)? as u16;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cd src-tauri && cargo test licensing::base32`
Expected: PASS, 4 tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/licensing/base32.rs src-tauri/src/licensing/mod.rs src-tauri/src/lib.rs
git commit -m "feat(licensing): add Crockford base32 codec for licence keys"
```

---

### Task 2: Licence key payload and signature verification

**Files:**
- Create: `src-tauri/src/licensing/key.rs`
- Modify: `src-tauri/src/licensing/mod.rs`
- Modify: `src-tauri/Cargo.toml`

**Interfaces:**
- Consumes: `licensing::base32::{encode, decode}` from Task 1.
- Produces:
  - `pub struct Licensee { pub name: String, pub email: String, pub issued: i64 }` (derives `Debug, Clone, PartialEq, Eq`)
  - `pub const KEY_VERSION: u8 = 1;`
  - `pub const PUBLIC_KEY: [u8; 32]`
  - `pub fn encode_key(payload: &Licensee, signing_key: &SigningKey) -> String`
  - `pub fn verify_with(text: &str, public_key: &[u8; 32]) -> Option<Licensee>`
  - `pub fn verify(text: &str) -> Option<Licensee>` — uses the embedded `PUBLIC_KEY`.

- [ ] **Step 1: Add dependencies**

In `src-tauri/Cargo.toml`, add to `[dependencies]`:

```toml
ed25519-dalek = { version = "2", features = ["rand_core"] }
```

Add a new section at the end of the file:

```toml
[dev-dependencies]
rand = "0.8"
```

- [ ] **Step 2: Write the failing test**

Create `src-tauri/src/licensing/key.rs` containing only the test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::OsRng;

    fn sample() -> Licensee {
        Licensee {
            name: "Ada Lovelace".to_string(),
            email: "ada@example.com".to_string(),
            issued: 1_758_585_600,
        }
    }

    #[test]
    fn a_signed_key_verifies_and_round_trips_the_licensee() {
        let signing = SigningKey::generate(&mut OsRng);
        let public = signing.verifying_key().to_bytes();
        let key = encode_key(&sample(), &signing);

        assert!(key.starts_with("FOLD-"));
        assert_eq!(verify_with(&key, &public), Some(sample()));
    }

    #[test]
    fn a_key_signed_by_a_different_private_key_is_rejected() {
        let signing = SigningKey::generate(&mut OsRng);
        let impostor = SigningKey::generate(&mut OsRng);
        let key = encode_key(&sample(), &impostor);

        assert_eq!(verify_with(&key, &signing.verifying_key().to_bytes()), None);
    }

    #[test]
    fn a_tampered_payload_is_rejected() {
        let signing = SigningKey::generate(&mut OsRng);
        let public = signing.verifying_key().to_bytes();
        let key = encode_key(&sample(), &signing);

        let body = key.strip_prefix("FOLD-").unwrap();
        let mut chars: Vec<char> = body.chars().filter(|c| *c != '-').collect();
        chars[4] = if chars[4] == 'Z' { 'Y' } else { 'Z' };
        let tampered = format!("FOLD-{}", chars.into_iter().collect::<String>());

        assert_eq!(verify_with(&tampered, &public), None);
    }

    #[test]
    fn an_unsupported_format_version_is_rejected() {
        let signing = SigningKey::generate(&mut OsRng);
        let public = signing.verifying_key().to_bytes();

        let mut payload = encode_payload(&sample());
        payload[0] = KEY_VERSION + 1;
        let signature = signing.sign(&payload).to_bytes();
        let mut body = payload;
        body.extend_from_slice(&signature);
        let key = format!("FOLD-{}", crate::licensing::base32::encode(&body));

        assert_eq!(verify_with(&key, &public), None);
    }

    #[test]
    fn malformed_input_is_rejected_without_panicking() {
        let public = SigningKey::generate(&mut OsRng).verifying_key().to_bytes();
        for input in ["", "FOLD-", "nonsense", "FOLD-UUUU", "FOLD-AAAAAAAA"] {
            assert_eq!(verify_with(input, &public), None, "accepted {input:?}");
        }
    }

    #[test]
    fn keys_are_grouped_into_five_character_blocks() {
        let signing = SigningKey::generate(&mut OsRng);
        let key = encode_key(&sample(), &signing);
        let groups: Vec<&str> = key.split('-').collect();

        assert_eq!(groups[0], "FOLD");
        let body_groups = &groups[1..];
        assert!(body_groups[..body_groups.len() - 1].iter().all(|g| g.len() == 5));
        assert!((1..=5).contains(&body_groups[body_groups.len() - 1].len()));
    }
}
```

- [ ] **Step 3: Run test to verify it fails**

Run: `cd src-tauri && cargo test licensing::key`
Expected: FAIL — `cannot find struct 'Licensee'`, `cannot find function 'encode_key'`.

- [ ] **Step 4: Write minimal implementation**

Prepend to `src-tauri/src/licensing/key.rs`:

```rust
//! Licence key format: a compact binary payload plus a 64-byte Ed25519
//! signature, rendered as grouped Crockford base32 behind a `FOLD-` prefix.
//!
//! The leading version byte is the only lever available for invalidating keys
//! in bulk — there is deliberately no revocation server — so a future release
//! can raise the accepted version and re-issue to genuine customers if a key
//! is ever leaked at scale.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

use super::base32;

pub const KEY_VERSION: u8 = 1;
const SIGNATURE_LEN: usize = 64;
const GROUP_LEN: usize = 5;

/// Replaced at release time with the real public key. The matching private key
/// lives offline and never enters this repository.
pub const PUBLIC_KEY: [u8; 32] = [0u8; 32];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Licensee {
    pub name: String,
    pub email: String,
    pub issued: i64,
}

fn encode_payload(payload: &Licensee) -> Vec<u8> {
    let mut out = vec![KEY_VERSION];
    for field in [payload.name.as_str(), payload.email.as_str()] {
        let bytes = field.as_bytes();
        let len = bytes.len().min(u8::MAX as usize);
        out.push(len as u8);
        out.extend_from_slice(&bytes[..len]);
    }
    out.extend_from_slice(&payload.issued.to_le_bytes());
    out
}

fn read_field(bytes: &[u8], cursor: &mut usize) -> Option<String> {
    let len = *bytes.get(*cursor)? as usize;
    *cursor += 1;
    let slice = bytes.get(*cursor..*cursor + len)?;
    *cursor += len;
    String::from_utf8(slice.to_vec()).ok()
}

fn decode_payload(bytes: &[u8]) -> Option<Licensee> {
    let mut cursor = 0usize;
    if *bytes.get(cursor)? != KEY_VERSION {
        return None;
    }
    cursor += 1;
    let name = read_field(bytes, &mut cursor)?;
    let email = read_field(bytes, &mut cursor)?;
    let issued = i64::from_le_bytes(bytes.get(cursor..cursor + 8)?.try_into().ok()?);
    Some(Licensee { name, email, issued })
}

fn group(text: &str) -> String {
    text.as_bytes()
        .chunks(GROUP_LEN)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join("-")
}

pub fn encode_key(payload: &Licensee, signing_key: &SigningKey) -> String {
    let body = encode_payload(payload);
    let signature = signing_key.sign(&body).to_bytes();
    let mut full = body;
    full.extend_from_slice(&signature);
    format!("FOLD-{}", group(&base32::encode(&full)))
}

pub fn verify_with(text: &str, public_key: &[u8; 32]) -> Option<Licensee> {
    let trimmed = text.trim();
    let body = trimmed
        .strip_prefix("FOLD-")
        .or_else(|| trimmed.strip_prefix("fold-"))?;
    let bytes = base32::decode(body)?;
    if bytes.len() <= SIGNATURE_LEN {
        return None;
    }
    let (payload, signature) = bytes.split_at(bytes.len() - SIGNATURE_LEN);

    let verifying = VerifyingKey::from_bytes(public_key).ok()?;
    let signature = Signature::from_slice(signature).ok()?;
    verifying.verify(payload, &signature).ok()?;

    decode_payload(payload)
}

pub fn verify(text: &str) -> Option<Licensee> {
    verify_with(text, &PUBLIC_KEY)
}
```

- [ ] **Step 5: Export the module**

Add to `src-tauri/src/licensing/mod.rs`:

```rust
pub mod key;
```

- [ ] **Step 6: Run test to verify it passes**

Run: `cd src-tauri && cargo test licensing::key`
Expected: PASS, 6 tests.

- [ ] **Step 7: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/licensing/key.rs src-tauri/src/licensing/mod.rs
git commit -m "feat(licensing): verify Ed25519-signed licence keys offline"
```

---

### Task 3: Trial marker storage

**Files:**
- Create: `src-tauri/src/licensing/markers.rs`
- Modify: `src-tauri/src/licensing/mod.rs`
- Modify: `src-tauri/Cargo.toml`

**Interfaces:**
- Consumes: `crate::native::credentials::{store_api_key, read_api_key, delete_api_key}` (existing).
- Produces:
  - `pub struct TrialRecord { pub first_run: i64, pub last_seen: i64 }` (derives `Debug, Clone, Copy, PartialEq, Eq`)
  - `pub trait TrialMarker: Send + Sync { fn read(&self) -> Option<TrialRecord>; fn write(&self, record: &TrialRecord); }`
  - `pub fn obfuscate(record: &TrialRecord) -> String` / `pub fn deobfuscate(text: &str) -> Option<TrialRecord>`
  - `pub struct CredentialMarker;`, `pub struct RegistryMarker;`, `pub struct ProgramDataMarker;`
  - `pub fn default_markers() -> Vec<Box<dyn TrialMarker>>`

- [ ] **Step 1: Add dependency**

In `src-tauri/Cargo.toml`, add to the existing `[target.'cfg(windows)'.dependencies]` section:

```toml
winreg = "0.52"
```

- [ ] **Step 2: Write the failing test**

Create `src-tauri/src/licensing/markers.rs` with only the test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obfuscation_round_trips_a_record() {
        let record = TrialRecord { first_run: 1_758_585_600, last_seen: 1_759_000_000 };
        assert_eq!(deobfuscate(&obfuscate(&record)), Some(record));
    }

    #[test]
    fn obfuscated_text_does_not_contain_the_readable_timestamps() {
        let record = TrialRecord { first_run: 1_758_585_600, last_seen: 1_759_000_000 };
        let text = obfuscate(&record);
        assert!(!text.contains("1758585600"));
        assert!(!text.contains("1759000000"));
    }

    #[test]
    fn deobfuscate_rejects_garbage_without_panicking() {
        for input in ["", "zz", "not-hex", "AABB"] {
            assert_eq!(deobfuscate(input), None, "accepted {input:?}");
        }
    }

    #[test]
    fn every_real_marker_backend_round_trips_through_windows() {
        let record = TrialRecord { first_run: 1_700_000_000, last_seen: 1_700_086_400 };
        let markers = default_markers();
        for marker in &markers {
            marker.write(&record);
            assert_eq!(marker.read(), Some(record));
        }
        for marker in &markers {
            marker.clear_for_test();
        }
        for marker in &markers {
            assert_eq!(marker.read(), None);
        }
    }
}
```

- [ ] **Step 3: Run test to verify it fails**

Run: `cd src-tauri && cargo test licensing::markers`
Expected: FAIL — `cannot find struct 'TrialRecord'`.

- [ ] **Step 4: Write minimal implementation**

Prepend to `src-tauri/src/licensing/markers.rs`:

```rust
//! Trial state is written to three independent locations, every one of which
//! survives uninstalling Foldown. Deleting any one or two heals from the
//! survivors on the next launch, so resetting the trial means finding all three.

use std::fs;
use std::path::PathBuf;

use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

use crate::native::credentials;

const OBFUSCATION_KEY: [u8; 8] = [0x5A, 0xC3, 0x91, 0x7E, 0x2B, 0xD4, 0x68, 0xAF];
const REGISTRY_PATH: &str = r"Software\Foldown";
const REGISTRY_VALUE: &str = "ui_state";
const CREDENTIAL_TARGET: &str = "trial";
const PROGRAMDATA_DIR: &str = "Foldown";
const PROGRAMDATA_FILE: &str = ".state";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrialRecord {
    pub first_run: i64,
    pub last_seen: i64,
}

/// Not encryption — just enough that the stored value isn't an obvious date to
/// someone browsing the registry. DPAPI does the real work in the credential
/// backend; the other two are deliberately cheap.
pub fn obfuscate(record: &TrialRecord) -> String {
    let mut bytes = Vec::with_capacity(16);
    bytes.extend_from_slice(&record.first_run.to_le_bytes());
    bytes.extend_from_slice(&record.last_seen.to_le_bytes());
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte ^= OBFUSCATION_KEY[i % OBFUSCATION_KEY.len()];
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn deobfuscate(text: &str) -> Option<TrialRecord> {
    if text.len() != 32 {
        return None;
    }
    let mut bytes = Vec::with_capacity(16);
    for chunk in text.as_bytes().chunks(2) {
        let pair = std::str::from_utf8(chunk).ok()?;
        bytes.push(u8::from_str_radix(pair, 16).ok()?);
    }
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte ^= OBFUSCATION_KEY[i % OBFUSCATION_KEY.len()];
    }
    Some(TrialRecord {
        first_run: i64::from_le_bytes(bytes[0..8].try_into().ok()?),
        last_seen: i64::from_le_bytes(bytes[8..16].try_into().ok()?),
    })
}

pub trait TrialMarker: Send + Sync {
    fn read(&self) -> Option<TrialRecord>;
    fn write(&self, record: &TrialRecord);
    #[cfg(test)]
    fn clear_for_test(&self);
}

pub struct CredentialMarker;

impl TrialMarker for CredentialMarker {
    fn read(&self) -> Option<TrialRecord> {
        credentials::read_api_key(CREDENTIAL_TARGET)
            .ok()
            .flatten()
            .as_deref()
            .and_then(deobfuscate)
    }
    fn write(&self, record: &TrialRecord) {
        let _ = credentials::store_api_key(CREDENTIAL_TARGET, &obfuscate(record));
    }
    #[cfg(test)]
    fn clear_for_test(&self) {
        let _ = credentials::delete_api_key(CREDENTIAL_TARGET);
    }
}

pub struct RegistryMarker;

impl TrialMarker for RegistryMarker {
    fn read(&self) -> Option<TrialRecord> {
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(REGISTRY_PATH, KEY_READ)
            .ok()?;
        let value: String = key.get_value(REGISTRY_VALUE).ok()?;
        deobfuscate(&value)
    }
    fn write(&self, record: &TrialRecord) {
        if let Ok((key, _)) =
            RegKey::predef(HKEY_CURRENT_USER).create_subkey_with_flags(REGISTRY_PATH, KEY_WRITE)
        {
            let _ = key.set_value(REGISTRY_VALUE, &obfuscate(record));
        }
    }
    #[cfg(test)]
    fn clear_for_test(&self) {
        if let Ok(key) =
            RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(REGISTRY_PATH, KEY_WRITE)
        {
            let _ = key.delete_value(REGISTRY_VALUE);
        }
    }
}

pub struct ProgramDataMarker;

impl ProgramDataMarker {
    fn path() -> Option<PathBuf> {
        let base = std::env::var_os("ProgramData")?;
        Some(PathBuf::from(base).join(PROGRAMDATA_DIR).join(PROGRAMDATA_FILE))
    }
}

impl TrialMarker for ProgramDataMarker {
    fn read(&self) -> Option<TrialRecord> {
        let contents = fs::read_to_string(Self::path()?).ok()?;
        deobfuscate(contents.trim())
    }
    fn write(&self, record: &TrialRecord) {
        if let Some(path) = Self::path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, obfuscate(record));
        }
    }
    #[cfg(test)]
    fn clear_for_test(&self) {
        if let Some(path) = Self::path() {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn default_markers() -> Vec<Box<dyn TrialMarker>> {
    vec![
        Box::new(CredentialMarker),
        Box::new(RegistryMarker),
        Box::new(ProgramDataMarker),
    ]
}
```

Note: `credentials::store_api_key` namespaces its target as `Foldown/ai-key/{provider}`, so passing `"trial"` yields `Foldown/ai-key/trial`. The name is slightly misleading but it reuses the audited DPAPI path verbatim — leave it rather than widening that module's API.

- [ ] **Step 5: Export the module**

Add to `src-tauri/src/licensing/mod.rs`:

```rust
pub mod markers;
```

- [ ] **Step 6: Run test to verify it passes**

Run: `cd src-tauri && cargo test licensing::markers -- --test-threads=1`
Expected: PASS, 4 tests. Single-threaded because `credentials.rs` documents Credential Manager races under the default multi-threaded runner.

- [ ] **Step 7: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/licensing/markers.rs src-tauri/src/licensing/mod.rs
git commit -m "feat(licensing): persist trial markers across credential store, registry, and ProgramData"
```

---

### Task 4: Trial resolution and clock-rollback detection

**Files:**
- Create: `src-tauri/src/licensing/trial.rs`
- Modify: `src-tauri/src/licensing/mod.rs`

**Interfaces:**
- Consumes: `licensing::markers::{TrialMarker, TrialRecord}` from Task 3.
- Produces:
  - `pub const TRIAL_DAYS: i64 = 14;`
  - `pub enum TrialOutcome { Active { days_remaining: i64 }, Expired }` (derives `Debug, Clone, Copy, PartialEq, Eq`)
  - `pub fn resolve(markers: &[Box<dyn TrialMarker>], now: i64) -> TrialOutcome`

- [ ] **Step 1: Write the failing test**

Create `src-tauri/src/licensing/trial.rs` with only the test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const DAY: i64 = 86_400;
    const START: i64 = 1_700_000_000;

    struct MemoryMarker(Mutex<Option<TrialRecord>>);

    impl MemoryMarker {
        fn empty() -> Box<dyn TrialMarker> {
            Box::new(MemoryMarker(Mutex::new(None)))
        }
        fn at(first_run: i64, last_seen: i64) -> Box<dyn TrialMarker> {
            Box::new(MemoryMarker(Mutex::new(Some(TrialRecord { first_run, last_seen }))))
        }
    }

    impl TrialMarker for MemoryMarker {
        fn read(&self) -> Option<TrialRecord> {
            *self.0.lock().unwrap()
        }
        fn write(&self, record: &TrialRecord) {
            *self.0.lock().unwrap() = Some(*record);
        }
        #[cfg(test)]
        fn clear_for_test(&self) {
            *self.0.lock().unwrap() = None;
        }
    }

    #[test]
    fn a_first_run_with_no_markers_starts_a_full_trial() {
        let markers = vec![MemoryMarker::empty(), MemoryMarker::empty()];
        assert_eq!(resolve(&markers, START), TrialOutcome::Active { days_remaining: 14 });
        for marker in &markers {
            assert_eq!(marker.read().map(|r| r.first_run), Some(START));
        }
    }

    #[test]
    fn the_trial_runs_through_day_fourteen_and_expires_on_day_fifteen() {
        let cases = [
            (0, TrialOutcome::Active { days_remaining: 14 }),
            (1, TrialOutcome::Active { days_remaining: 13 }),
            (13, TrialOutcome::Active { days_remaining: 1 }),
            (14, TrialOutcome::Expired),
            (15, TrialOutcome::Expired),
            (400, TrialOutcome::Expired),
        ];
        for (elapsed_days, expected) in cases {
            let markers = vec![MemoryMarker::at(START, START)];
            assert_eq!(resolve(&markers, START + elapsed_days * DAY), expected, "at day {elapsed_days}");
        }
    }

    #[test]
    fn the_earliest_first_run_wins_across_disagreeing_markers() {
        let markers = vec![
            MemoryMarker::at(START + 10 * DAY, START + 10 * DAY),
            MemoryMarker::at(START, START),
            MemoryMarker::empty(),
        ];
        assert_eq!(
            resolve(&markers, START + 10 * DAY),
            TrialOutcome::Active { days_remaining: 4 }
        );
    }

    #[test]
    fn a_deleted_marker_heals_from_the_survivors() {
        let markers = vec![MemoryMarker::empty(), MemoryMarker::at(START, START)];
        resolve(&markers, START + DAY);
        assert_eq!(markers[0].read().map(|r| r.first_run), Some(START));
    }

    #[test]
    fn winding_the_clock_back_beyond_the_tolerance_expires_the_trial() {
        let markers = vec![MemoryMarker::at(START, START + 5 * DAY)];
        assert_eq!(resolve(&markers, START + 3 * DAY), TrialOutcome::Expired);
    }

    #[test]
    fn a_small_backwards_clock_correction_is_tolerated() {
        let markers = vec![MemoryMarker::at(START, START + 5 * DAY)];
        assert_eq!(
            resolve(&markers, START + 5 * DAY - DAY / 2),
            TrialOutcome::Active { days_remaining: 10 }
        );
    }

    #[test]
    fn last_seen_advances_to_the_current_time() {
        let markers = vec![MemoryMarker::at(START, START), MemoryMarker::at(START, START + 2 * DAY)];
        resolve(&markers, START + 3 * DAY);
        for marker in &markers {
            assert_eq!(marker.read().map(|r| r.last_seen), Some(START + 3 * DAY));
        }
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd src-tauri && cargo test licensing::trial`
Expected: FAIL — `cannot find function 'resolve'`.

- [ ] **Step 3: Write minimal implementation**

Prepend to `src-tauri/src/licensing/trial.rs`:

```rust
//! Resolves the trial window from whatever markers survive on this machine.
//! Earliest `first_run` wins so restoring an older marker can never extend the
//! trial, and latest `last_seen` wins so the rollback check sees the furthest
//! point in time the app has ever observed.

use super::markers::{TrialMarker, TrialRecord};

pub const TRIAL_DAYS: i64 = 14;
const DAY: i64 = 86_400;
/// Absorbs timezone shifts and routine clock corrections without allowing a
/// meaningful trial extension.
const ROLLBACK_TOLERANCE: i64 = DAY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialOutcome {
    Active { days_remaining: i64 },
    Expired,
}

pub fn resolve(markers: &[Box<dyn TrialMarker>], now: i64) -> TrialOutcome {
    let found: Vec<TrialRecord> = markers.iter().filter_map(|m| m.read()).collect();

    let first_run = found.iter().map(|r| r.first_run).min().unwrap_or(now);
    let last_seen = found.iter().map(|r| r.last_seen).max().unwrap_or(now);

    let healed = TrialRecord {
        first_run,
        last_seen: last_seen.max(now),
    };
    for marker in markers {
        marker.write(&healed);
    }

    if now < last_seen - ROLLBACK_TOLERANCE {
        return TrialOutcome::Expired;
    }

    let elapsed_days = (now - first_run) / DAY;
    if elapsed_days >= TRIAL_DAYS {
        TrialOutcome::Expired
    } else {
        TrialOutcome::Active { days_remaining: TRIAL_DAYS - elapsed_days }
    }
}
```

- [ ] **Step 4: Export the module**

Add to `src-tauri/src/licensing/mod.rs`:

```rust
pub mod trial;
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cd src-tauri && cargo test licensing::trial`
Expected: PASS, 7 tests.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/licensing/trial.rs src-tauri/src/licensing/mod.rs
git commit -m "feat(licensing): resolve trial window with marker healing and rollback detection"
```

---

### Task 5: Licence state resolution and commands

**Files:**
- Create: `src-tauri/src/licensing/gate.rs`
- Create: `src-tauri/src/commands/license.rs`
- Modify: `src-tauri/src/licensing/mod.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `licensing::key::{verify_with, Licensee, PUBLIC_KEY}` (Task 2), `licensing::markers::{TrialMarker, default_markers}` (Task 3), `licensing::trial::{resolve, TrialOutcome}` (Task 4).
- Produces:
  - `pub enum LicenseState { Trial { days_remaining: i64 }, Licensed { name: String, email: String }, Expired }` — serialised to the frontend as `{ kind: "trial", daysRemaining }`, `{ kind: "licensed", name, email }`, `{ kind: "expired" }`.
  - `pub fn resolve_state(stored_key: Option<&str>, public_key: &[u8; 32], markers: &[Box<dyn TrialMarker>], now: i64) -> LicenseState`
  - `pub struct LicenseGate` with `new()`, `state() -> LicenseState`, `require_active() -> AppResult<()>`, `activate(&str) -> AppResult<LicenseState>`, `clear() -> AppResult<LicenseState>`.
  - Commands `get_license_status`, `activate_license`, `clear_license`.

- [ ] **Step 1: Write the failing test**

Create `src-tauri/src/licensing/gate.rs` with only the test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::licensing::key::encode_key;
    use crate::licensing::markers::TrialRecord;
    use ed25519_dalek::SigningKey;
    use rand::rngs::OsRng;
    use std::sync::Mutex;

    const DAY: i64 = 86_400;
    const START: i64 = 1_700_000_000;

    struct MemoryMarker(Mutex<Option<TrialRecord>>);

    impl MemoryMarker {
        fn empty() -> Box<dyn TrialMarker> {
            Box::new(MemoryMarker(Mutex::new(None)))
        }
        fn at(first_run: i64) -> Box<dyn TrialMarker> {
            Box::new(MemoryMarker(Mutex::new(Some(TrialRecord {
                first_run,
                last_seen: first_run,
            }))))
        }
    }

    impl TrialMarker for MemoryMarker {
        fn read(&self) -> Option<TrialRecord> {
            *self.0.lock().unwrap()
        }
        fn write(&self, record: &TrialRecord) {
            *self.0.lock().unwrap() = Some(*record);
        }
        #[cfg(test)]
        fn clear_for_test(&self) {
            *self.0.lock().unwrap() = None;
        }
    }

    fn signed_key(signing: &SigningKey) -> String {
        encode_key(
            &Licensee {
                name: "Ada Lovelace".to_string(),
                email: "ada@example.com".to_string(),
                issued: START,
            },
            signing,
        )
    }

    #[test]
    fn no_stored_key_inside_the_window_is_a_trial() {
        let public = SigningKey::generate(&mut OsRng).verifying_key().to_bytes();
        let markers = vec![MemoryMarker::at(START)];
        assert_eq!(
            resolve_state(None, &public, &markers, START + DAY),
            LicenseState::Trial { days_remaining: 13 }
        );
    }

    #[test]
    fn no_stored_key_past_the_window_is_expired() {
        let public = SigningKey::generate(&mut OsRng).verifying_key().to_bytes();
        let markers = vec![MemoryMarker::at(START)];
        assert_eq!(
            resolve_state(None, &public, &markers, START + 20 * DAY),
            LicenseState::Expired
        );
    }

    #[test]
    fn a_valid_stored_key_outranks_an_expired_trial() {
        let signing = SigningKey::generate(&mut OsRng);
        let public = signing.verifying_key().to_bytes();
        let markers = vec![MemoryMarker::at(START)];

        assert_eq!(
            resolve_state(Some(&signed_key(&signing)), &public, &markers, START + 900 * DAY),
            LicenseState::Licensed {
                name: "Ada Lovelace".to_string(),
                email: "ada@example.com".to_string(),
            }
        );
    }

    #[test]
    fn a_valid_stored_key_also_outranks_a_running_trial() {
        let signing = SigningKey::generate(&mut OsRng);
        let public = signing.verifying_key().to_bytes();
        let markers = vec![MemoryMarker::at(START)];

        assert!(matches!(
            resolve_state(Some(&signed_key(&signing)), &public, &markers, START + DAY),
            LicenseState::Licensed { .. }
        ));
    }

    #[test]
    fn a_forged_stored_key_falls_back_to_the_trial() {
        let impostor = SigningKey::generate(&mut OsRng);
        let real_public = SigningKey::generate(&mut OsRng).verifying_key().to_bytes();
        let markers = vec![MemoryMarker::at(START)];

        assert_eq!(
            resolve_state(Some(&signed_key(&impostor)), &real_public, &markers, START + DAY),
            LicenseState::Trial { days_remaining: 13 }
        );
    }

    #[test]
    fn a_first_run_with_no_markers_and_no_key_is_a_full_trial() {
        let public = SigningKey::generate(&mut OsRng).verifying_key().to_bytes();
        let markers = vec![MemoryMarker::empty()];
        assert_eq!(
            resolve_state(None, &public, &markers, START),
            LicenseState::Trial { days_remaining: 14 }
        );
    }

    #[test]
    fn only_trial_and_licensed_states_are_active() {
        assert!(LicenseState::Trial { days_remaining: 1 }.is_active());
        assert!(LicenseState::Licensed {
            name: "A".into(),
            email: "a@b.c".into()
        }
        .is_active());
        assert!(!LicenseState::Expired.is_active());
    }

    #[test]
    fn states_serialise_in_the_shape_the_frontend_expects() {
        let trial = serde_json::to_value(LicenseState::Trial { days_remaining: 3 }).unwrap();
        assert_eq!(trial["kind"], "trial");
        assert_eq!(trial["daysRemaining"], 3);

        let licensed = serde_json::to_value(LicenseState::Licensed {
            name: "Ada".into(),
            email: "ada@example.com".into(),
        })
        .unwrap();
        assert_eq!(licensed["kind"], "licensed");
        assert_eq!(licensed["name"], "Ada");

        let expired = serde_json::to_value(LicenseState::Expired).unwrap();
        assert_eq!(expired["kind"], "expired");
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd src-tauri && cargo test licensing::gate`
Expected: FAIL — `cannot find function 'resolve_state'`.

- [ ] **Step 3: Write minimal implementation**

Prepend to `src-tauri/src/licensing/gate.rs`:

```rust
//! The single choke point for "is this copy of Foldown allowed to do work".
//!
//! A stored licence always outranks trial state, so activating mid-trial is
//! permitted and permanent. An unreadable or forged stored key is ignored
//! rather than fatal — it falls back to whatever the trial markers say.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::native::credentials;

use super::key::{verify, verify_with, Licensee, PUBLIC_KEY};
use super::markers::{default_markers, TrialMarker};
use super::trial::{resolve, TrialOutcome};

const LICENSE_CREDENTIAL_TARGET: &str = "license";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LicenseState {
    Trial {
        #[serde(rename = "daysRemaining")]
        days_remaining: i64,
    },
    Licensed {
        name: String,
        email: String,
    },
    Expired,
}

impl LicenseState {
    pub fn is_active(&self) -> bool {
        !matches!(self, LicenseState::Expired)
    }
}

pub fn resolve_state(
    stored_key: Option<&str>,
    public_key: &[u8; 32],
    markers: &[Box<dyn TrialMarker>],
    now: i64,
) -> LicenseState {
    if let Some(Licensee { name, email, .. }) =
        stored_key.and_then(|key| verify_with(key, public_key))
    {
        return LicenseState::Licensed { name, email };
    }
    match resolve(markers, now) {
        TrialOutcome::Active { days_remaining } => LicenseState::Trial { days_remaining },
        TrialOutcome::Expired => LicenseState::Expired,
    }
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn stored_license() -> Option<String> {
    credentials::read_api_key(LICENSE_CREDENTIAL_TARGET).ok().flatten()
}

pub struct LicenseGate {
    state: Mutex<LicenseState>,
    markers: Vec<Box<dyn TrialMarker>>,
}

impl LicenseGate {
    pub fn new() -> Self {
        let markers = default_markers();
        let state = resolve_state(stored_license().as_deref(), &PUBLIC_KEY, &markers, now_unix());
        Self {
            state: Mutex::new(state),
            markers,
        }
    }

    pub fn state(&self) -> LicenseState {
        self.state.lock().unwrap().clone()
    }

    pub fn require_active(&self) -> AppResult<()> {
        if self.state.lock().unwrap().is_active() {
            Ok(())
        } else {
            Err(AppError::Message(
                "Your Foldown trial has ended. Enter a licence key to continue.".to_string(),
            ))
        }
    }

    pub fn activate(&self, key: &str) -> AppResult<LicenseState> {
        let trimmed = key.trim();
        if verify(trimmed).is_none() {
            return Err(AppError::Message(
                "That licence key was not recognised. Check it and try again.".to_string(),
            ));
        }
        credentials::store_api_key(LICENSE_CREDENTIAL_TARGET, trimmed)?;
        self.refresh()
    }

    pub fn clear(&self) -> AppResult<LicenseState> {
        credentials::delete_api_key(LICENSE_CREDENTIAL_TARGET)?;
        self.refresh()
    }

    fn refresh(&self) -> AppResult<LicenseState> {
        let next = resolve_state(
            stored_license().as_deref(),
            &PUBLIC_KEY,
            &self.markers,
            now_unix(),
        );
        *self.state.lock().unwrap() = next.clone();
        Ok(next)
    }
}

impl Default for LicenseGate {
    fn default() -> Self {
        Self::new()
    }
}
```

- [ ] **Step 4: Export the module**

Add to `src-tauri/src/licensing/mod.rs`:

```rust
pub mod gate;
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cd src-tauri && cargo test licensing::gate`
Expected: PASS, 8 tests.

- [ ] **Step 6: Add the commands**

Create `src-tauri/src/commands/license.rs`:

```rust
use tauri::State;

use crate::error::AppResult;
use crate::licensing::gate::{LicenseGate, LicenseState};

#[tauri::command]
pub fn get_license_status(gate: State<LicenseGate>) -> LicenseState {
    gate.state()
}

#[tauri::command]
pub fn activate_license(gate: State<LicenseGate>, key: String) -> AppResult<LicenseState> {
    gate.activate(&key)
}

#[tauri::command]
pub fn clear_license(gate: State<LicenseGate>) -> AppResult<LicenseState> {
    gate.clear()
}
```

Add `pub mod license;` to `src-tauri/src/commands/mod.rs`, in alphabetical position.

- [ ] **Step 7: Wire the gate into the app**

In `src-tauri/src/lib.rs`, add to the `use` block:

```rust
use licensing::gate::LicenseGate;
```

Inside `.setup(|app| {`, alongside the other `app.manage(...)` calls, add:

```rust
app.manage(LicenseGate::new());
```

Add to `tauri::generate_handler![...]`:

```rust
commands::license::get_license_status,
commands::license::activate_license,
commands::license::clear_license,
```

- [ ] **Step 8: Verify the app compiles**

Run: `cd src-tauri && cargo build`
Expected: builds with no errors.

- [ ] **Step 9: Commit**

```bash
git add src-tauri/src/licensing/gate.rs src-tauri/src/licensing/mod.rs src-tauri/src/commands/license.rs src-tauri/src/commands/mod.rs src-tauri/src/lib.rs
git commit -m "feat(licensing): add licence gate state and activation commands"
```

---

### Task 6: Enforce the gate across mutating and premium commands

**Files:**
- Create: `src-tauri/src/licensing/coverage.rs`
- Modify: `src-tauri/src/licensing/mod.rs`
- Modify: `src-tauri/src/commands/files.rs`
- Modify: `src-tauri/src/commands/history.rs`
- Modify: `src-tauri/src/commands/convert.rs`
- Modify: `src-tauri/src/commands/pdf_export.rs`
- Modify: `src-tauri/src/ai/commands.rs`

**Interfaces:**
- Consumes: `LicenseGate::require_active()` from Task 5.
- Produces: no new public API. Every gated command gains a `gate: State<LicenseGate>` parameter. Tauri injects `State` automatically, so **no frontend call site changes**.

The gated set is exactly these fourteen command groups: `save_file`, `create_file`, `create_folder`, `move_path`, `delete_path`, `duplicate_path`, `import_file`, `import_image_asset`, `import_image_asset_bytes`, `restore_history_snapshot`, `convert_document`, `bulk_convert_documents`, `export_webview_to_pdf`, and every `#[tauri::command]` in `src-tauri/src/ai/commands.rs`.

- [ ] **Step 1: Write the failing test**

Create `src-tauri/src/licensing/coverage.rs`:

```rust
//! Guards against the most likely regression in this whole feature: someone
//! adds or edits a mutating command and forgets the licence check. Reading the
//! source is crude, but a missing gate is silent at runtime until it costs a
//! sale, and Tauri's `State` injection makes true command-level unit tests
//! disproportionately expensive here.

#[cfg(test)]
mod tests {
    /// Returns the source text of each `#[tauri::command]` function in `source`,
    /// keyed by function name.
    fn command_bodies(source: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for chunk in source.split("#[tauri::command]").skip(1) {
            let Some(name_start) = chunk.find("pub fn ").or_else(|| chunk.find("pub async fn "))
            else {
                continue;
            };
            let after = &chunk[name_start..];
            let after = after
                .trim_start_matches("pub async fn ")
                .trim_start_matches("pub fn ");
            let Some(paren) = after.find('(') else { continue };
            let name = after[..paren].trim().to_string();
            out.push((name, chunk.to_string()));
        }
        out
    }

    fn assert_gated(source: &str, expected: &[&str]) {
        let bodies = command_bodies(source);
        for name in expected {
            let body = bodies
                .iter()
                .find(|(n, _)| n == name)
                .unwrap_or_else(|| panic!("no #[tauri::command] named {name} found"));
            assert!(
                body.1.contains("require_active"),
                "command {name} is not behind require_active()"
            );
        }
    }

    #[test]
    fn extracts_command_names_from_source() {
        let source = "#[tauri::command]\npub fn alpha(x: u8) {}\n#[tauri::command]\npub async fn beta() {}";
        let names: Vec<String> = command_bodies(source).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, vec!["alpha".to_string(), "beta".to_string()]);
    }

    #[test]
    fn every_mutating_file_command_is_gated() {
        assert_gated(
            include_str!("../commands/files.rs"),
            &[
                "save_file",
                "create_file",
                "create_folder",
                "move_path",
                "delete_path",
                "duplicate_path",
                "import_file",
                "import_image_asset",
                "import_image_asset_bytes",
            ],
        );
    }

    #[test]
    fn read_only_file_commands_are_not_gated() {
        let bodies = command_bodies(include_str!("../commands/files.rs"));
        let read_file = bodies.iter().find(|(n, _)| n == "read_file").unwrap();
        assert!(
            !read_file.1.contains("require_active"),
            "read_file must stay open so an expired install can still reach its own content"
        );
    }

    #[test]
    fn history_restore_is_gated() {
        assert_gated(include_str!("../commands/history.rs"), &["restore_history_snapshot"]);
    }

    #[test]
    fn conversion_and_export_commands_are_gated() {
        assert_gated(
            include_str!("../commands/convert.rs"),
            &["convert_document", "bulk_convert_documents"],
        );
        assert_gated(
            include_str!("../commands/pdf_export.rs"),
            &["export_webview_to_pdf"],
        );
    }

    #[test]
    fn every_ai_command_is_gated() {
        let source = include_str!("../ai/commands.rs");
        for (name, body) in command_bodies(source) {
            assert!(
                body.contains("require_active"),
                "AI command {name} is not behind require_active()"
            );
        }
    }
}
```

Add to `src-tauri/src/licensing/mod.rs`:

```rust
mod coverage;
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd src-tauri && cargo test licensing::coverage`
Expected: `extracts_command_names_from_source` PASSES; the other five FAIL with "command save_file is not behind require_active()" and similar.

- [ ] **Step 3: Gate the file commands**

In `src-tauri/src/commands/files.rs`, add to the imports:

```rust
use crate::licensing::gate::LicenseGate;
```

For each of `save_file`, `create_file`, `create_folder`, `move_path`, `delete_path`, `duplicate_path`, `import_file`, `import_image_asset`, `import_image_asset_bytes`: add `gate: State<LicenseGate>,` as the **first** parameter and `gate.require_active()?;` as the **first** statement of the body.

Worked example — `save_file` becomes:

```rust
#[tauri::command]
pub fn save_file(
    gate: State<LicenseGate>,
    active: State<ActiveWorkspace>,
    index: State<KnowledgeIndex>,
    path: String,
    workspace_root: String,
    contents: String,
) -> AppResult<()> {
    gate.require_active()?;
    let root = active.require(Path::new(&workspace_root))?;
    // ...unchanged body...
}
```

Leave `read_file` untouched.

- [ ] **Step 4: Gate history, convert, PDF export, and AI commands**

Apply the identical two-line change (`gate: State<LicenseGate>` parameter, `gate.require_active()?;` first statement) to:

- `restore_history_snapshot` in `src-tauri/src/commands/history.rs`
- `convert_document` and `bulk_convert_documents` in `src-tauri/src/commands/convert.rs`
- `export_webview_to_pdf` in `src-tauri/src/commands/pdf_export.rs`
- every `#[tauri::command]` in `src-tauri/src/ai/commands.rs`

Each file needs `use crate::licensing::gate::LicenseGate;` and, if not already present, `use tauri::State;`.

For `async` commands, use `gate: State<'_, LicenseGate>` — Tauri requires the explicit lifetime on `State` in async command signatures.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cd src-tauri && cargo test licensing`
Expected: PASS, all licensing tests including the six coverage tests.

- [ ] **Step 6: Verify the whole app still builds**

Run: `cd src-tauri && cargo build`
Expected: builds with no errors. Tauri injects `State` parameters automatically, so no frontend call sites change.

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/licensing/ src-tauri/src/commands/ src-tauri/src/ai/commands.rs
git commit -m "feat(licensing): gate mutating and premium commands behind the licence check"
```

---

### Task 7: Key generation CLI

**Files:**
- Create: `tools/keygen/Cargo.toml`
- Create: `tools/keygen/src/main.rs`
- Create: `tools/keygen/README.md`
- Modify: `src-tauri/src/lib.rs` (make `licensing` public)
- Modify: `.gitignore`

**Interfaces:**
- Consumes: `foldown_lib::licensing::key::{encode_key, Licensee}` from Task 2.
- Produces: a standalone binary. Not linked into the shipped app.

- [ ] **Step 1: Make the licensing module reachable**

In `src-tauri/src/lib.rs`, change `mod licensing;` to:

```rust
pub mod licensing;
```

- [ ] **Step 2: Create the tool**

Create `tools/keygen/Cargo.toml`:

```toml
[package]
name = "foldown-keygen"
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
foldown_lib = { path = "../../src-tauri" }
ed25519-dalek = { version = "2", features = ["rand_core"] }
rand = "0.8"
hex = "0.4"
```

Create `tools/keygen/src/main.rs`:

```rust
//! Offline licence key generator. Never deployed, never bundled with the app.
//!
//! Usage:
//!   foldown-keygen genkey
//!   FOLDOWN_SIGNING_KEY=<hex> foldown-keygen sign "Ada Lovelace" ada@example.com
//!
//! `genkey` is run exactly once, ever. Store the printed private key in a
//! password manager and paste the public key into src-tauri/src/licensing/key.rs.

use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::SigningKey;
use foldown_lib::licensing::key::{encode_key, Licensee};
use rand::rngs::OsRng;

fn genkey() {
    let signing = SigningKey::generate(&mut OsRng);
    println!("private key (store offline, never commit):");
    println!("  {}", hex::encode(signing.to_bytes()));
    println!();
    println!("public key — paste into src-tauri/src/licensing/key.rs as PUBLIC_KEY:");
    println!("  {:?}", signing.verifying_key().to_bytes());
}

fn sign(name: &str, email: &str) -> Result<(), String> {
    let hex_key = std::env::var("FOLDOWN_SIGNING_KEY")
        .map_err(|_| "FOLDOWN_SIGNING_KEY is not set".to_string())?;
    let bytes = hex::decode(hex_key.trim()).map_err(|e| format!("signing key is not hex: {e}"))?;
    let bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "signing key must be 32 bytes".to_string())?;
    let signing = SigningKey::from_bytes(&bytes);

    let issued = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let key = encode_key(
        &Licensee {
            name: name.to_string(),
            email: email.to_string(),
            issued,
        },
        &signing,
    );
    println!("{key}");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("genkey") => {
            genkey();
            Ok(())
        }
        Some("sign") => match (args.get(2), args.get(3)) {
            (Some(name), Some(email)) => sign(name, email),
            _ => Err("usage: foldown-keygen sign \"<name>\" <email>".to_string()),
        },
        _ => Err("usage: foldown-keygen [genkey|sign]".to_string()),
    };

    if let Err(message) = result {
        eprintln!("error: {message}");
        std::process::exit(1);
    }
}
```

- [ ] **Step 3: Keep private keys out of the repository**

Append to `.gitignore`:

```
# Licence signing material — must never be committed
*.signing-key
tools/keygen/*.key
```

- [ ] **Step 4: Write the tool's README**

Create `tools/keygen/README.md`:

```markdown
# foldown-keygen

Offline licence key generator. Not part of the shipped application.

## One-time setup

    cargo run -p foldown-keygen -- genkey

Store the private key in a password manager. Paste the public key array into
`PUBLIC_KEY` in `src-tauri/src/licensing/key.rs`.

The private key must never be committed, pasted into an issue, or placed in
any build configuration.

## Issuing a key

    FOLDOWN_SIGNING_KEY=<hex> cargo run -p foldown-keygen -- sign "Ada Lovelace" ada@example.com

Prints a `FOLD-…` key to stdout. Email it to the customer and record the
purchase against their name and email so the key can be re-issued if the
format version is ever raised.
```

- [ ] **Step 5: Verify the tool works end to end**

Run:

```bash
cd tools/keygen && cargo run -- genkey
```

Expected: prints a hex private key and a 32-element public key array.

Then take the printed private key and run:

```bash
FOLDOWN_SIGNING_KEY=<the hex from above> cargo run -- sign "Test User" test@example.com
```

Expected: prints a key beginning `FOLD-`.

- [ ] **Step 6: Commit**

```bash
git add tools/keygen .gitignore src-tauri/src/lib.rs
git commit -m "feat(licensing): add offline key generation CLI"
```

---

### Task 8: Frontend licence logic, types, and store

**Files:**
- Create: `src/lib/licenseView.ts`
- Create: `src/lib/licenseView.test.ts`
- Create: `src/stores/license.ts`
- Modify: `src/lib/types.ts`
- Modify: `src/lib/tauriApi.ts`

**Interfaces:**
- Consumes: the `get_license_status` / `activate_license` / `clear_license` commands from Task 5.
- Produces:
  - `type LicenseState` in `src/lib/types.ts`
  - `isLocked`, `shouldShowTrialBanner`, `trialBannerText`, `licenseSummary`, `normalizeKeyInput`, `TRIAL_BANNER_THRESHOLD_DAYS`, `PURCHASE_URL` in `src/lib/licenseView.ts`
  - `useLicenseStore` with `{ state, loading, error, init, activate, clear }`

- [ ] **Step 1: Write the failing test**

Create `src/lib/licenseView.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import {
  isLocked,
  licenseSummary,
  normalizeKeyInput,
  shouldShowTrialBanner,
  trialBannerText,
  TRIAL_BANNER_THRESHOLD_DAYS,
} from "./licenseView";
import type { LicenseState } from "./types";

const trial = (daysRemaining: number): LicenseState => ({ kind: "trial", daysRemaining });
const licensed: LicenseState = { kind: "licensed", name: "Ada Lovelace", email: "ada@example.com" };
const expired: LicenseState = { kind: "expired" };

describe("isLocked", () => {
  it("locks the app only when the licence state is expired", () => {
    expect(isLocked(expired)).toBe(true);
    expect(isLocked(trial(1))).toBe(false);
    expect(isLocked(licensed)).toBe(false);
  });

  it("does not lock while the status is still unknown", () => {
    expect(isLocked(null)).toBe(false);
  });
});

describe("shouldShowTrialBanner", () => {
  it("shows the banner only inside the final five days of a trial", () => {
    expect(shouldShowTrialBanner(trial(TRIAL_BANNER_THRESHOLD_DAYS))).toBe(true);
    expect(shouldShowTrialBanner(trial(1))).toBe(true);
    expect(shouldShowTrialBanner(trial(TRIAL_BANNER_THRESHOLD_DAYS + 1))).toBe(false);
    expect(shouldShowTrialBanner(trial(14))).toBe(false);
  });

  it("never shows the banner when licensed, expired, or unknown", () => {
    expect(shouldShowTrialBanner(licensed)).toBe(false);
    expect(shouldShowTrialBanner(expired)).toBe(false);
    expect(shouldShowTrialBanner(null)).toBe(false);
  });
});

describe("trialBannerText", () => {
  it("uses the singular form on the final day", () => {
    expect(trialBannerText(trial(1))).toBe("1 day left in your Foldown trial");
  });

  it("uses the plural form otherwise", () => {
    expect(trialBannerText(trial(5))).toBe("5 days left in your Foldown trial");
  });

  it("returns null when no banner is warranted", () => {
    expect(trialBannerText(trial(14))).toBeNull();
    expect(trialBannerText(licensed)).toBeNull();
    expect(trialBannerText(null)).toBeNull();
  });
});

describe("licenseSummary", () => {
  it("names the licensee when activated", () => {
    expect(licenseSummary(licensed)).toBe("Licensed to Ada Lovelace (ada@example.com)");
  });

  it("describes a running trial", () => {
    expect(licenseSummary(trial(9))).toBe("Trial — 9 days remaining");
    expect(licenseSummary(trial(1))).toBe("Trial — 1 day remaining");
  });

  it("describes an expired trial", () => {
    expect(licenseSummary(expired)).toBe("Trial ended — not activated");
  });

  it("describes an unknown state", () => {
    expect(licenseSummary(null)).toBe("Checking licence…");
  });
});

describe("normalizeKeyInput", () => {
  it("strips surrounding whitespace and uppercases", () => {
    expect(normalizeKeyInput("  fold-abcde-fghij  ")).toBe("FOLD-ABCDE-FGHIJ");
  });

  it("collapses internal whitespace introduced by copy and paste", () => {
    expect(normalizeKeyInput("FOLD-ABCDE\n-FGHIJ")).toBe("FOLD-ABCDE-FGHIJ");
  });

  it("leaves an empty input empty", () => {
    expect(normalizeKeyInput("   ")).toBe("");
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `npm test -- licenseView`
Expected: FAIL — cannot resolve `./licenseView`.

- [ ] **Step 3: Add the shared type**

Append to `src/lib/types.ts`:

```ts
export type LicenseState =
  | { kind: "trial"; daysRemaining: number }
  | { kind: "licensed"; name: string; email: string }
  | { kind: "expired" };
```

- [ ] **Step 4: Write minimal implementation**

Create `src/lib/licenseView.ts`:

```ts
import type { LicenseState } from "./types";

/** Nagging from day one converts nobody; the last stretch is what matters. */
export const TRIAL_BANNER_THRESHOLD_DAYS = 5;

/** Replaced with the live Stripe Payment Link before the 1.5.0 release. */
export const PURCHASE_URL = "https://foldown.app/buy";

/** `null` means the status has not come back from the backend yet. */
export function isLocked(state: LicenseState | null): boolean {
  return state?.kind === "expired";
}

export function shouldShowTrialBanner(state: LicenseState | null): boolean {
  return state?.kind === "trial" && state.daysRemaining <= TRIAL_BANNER_THRESHOLD_DAYS;
}

function dayWord(count: number): string {
  return count === 1 ? "day" : "days";
}

export function trialBannerText(state: LicenseState | null): string | null {
  if (!shouldShowTrialBanner(state) || state?.kind !== "trial") return null;
  return `${state.daysRemaining} ${dayWord(state.daysRemaining)} left in your Foldown trial`;
}

export function licenseSummary(state: LicenseState | null): string {
  if (!state) return "Checking licence…";
  switch (state.kind) {
    case "licensed":
      return `Licensed to ${state.name} (${state.email})`;
    case "trial":
      return `Trial — ${state.daysRemaining} ${dayWord(state.daysRemaining)} remaining`;
    case "expired":
      return "Trial ended — not activated";
  }
}

export function normalizeKeyInput(raw: string): string {
  return raw.replace(/\s+/g, "").toUpperCase();
}
```

- [ ] **Step 5: Run test to verify it passes**

Run: `npm test -- licenseView`
Expected: PASS, 14 assertions across 5 describe blocks.

- [ ] **Step 6: Add the API wrappers**

In `src/lib/tauriApi.ts`, add `LicenseState` to the existing `import type { ... } from "./types";` list, then append:

```ts
export function getLicenseStatus(): Promise<LicenseState> {
  return invoke<LicenseState>("get_license_status");
}

export function activateLicense(key: string): Promise<LicenseState> {
  return invoke<LicenseState>("activate_license", { key });
}

export function clearLicense(): Promise<LicenseState> {
  return invoke<LicenseState>("clear_license");
}
```

- [ ] **Step 7: Add the store**

Create `src/stores/license.ts`:

```ts
import { create } from "zustand";
import { activateLicense, clearLicense, getLicenseStatus } from "../lib/tauriApi";
import { normalizeKeyInput } from "../lib/licenseView";
import type { LicenseState } from "../lib/types";

interface LicenseStoreState {
  state: LicenseState | null;
  activating: boolean;
  error: string | null;

  init: () => Promise<void>;
  activate: (key: string) => Promise<boolean>;
  clear: () => Promise<void>;
}

export const useLicenseStore = create<LicenseStoreState>((set) => ({
  state: null,
  activating: false,
  error: null,

  init: async () => {
    try {
      set({ state: await getLicenseStatus(), error: null });
    } catch {
      // A status we cannot read must not lock a paying customer out, so this
      // leaves `state` null and the app unlocked.
    }
  },

  activate: async (key) => {
    const normalized = normalizeKeyInput(key);
    if (!normalized) {
      set({ error: "Enter your licence key." });
      return false;
    }
    set({ activating: true, error: null });
    try {
      set({ state: await activateLicense(normalized), activating: false });
      return true;
    } catch (error) {
      set({ activating: false, error: String(error) });
      return false;
    }
  },

  clear: async () => {
    try {
      set({ state: await clearLicense(), error: null });
    } catch (error) {
      set({ error: String(error) });
    }
  },
}));
```

- [ ] **Step 8: Verify the whole frontend still builds and tests pass**

Run: `npm test && npm run build`
Expected: all tests pass, TypeScript compiles clean.

- [ ] **Step 9: Commit**

```bash
git add src/lib/licenseView.ts src/lib/licenseView.test.ts src/lib/types.ts src/lib/tauriApi.ts src/stores/license.ts
git commit -m "feat(licensing): add frontend licence state, view logic, and store"
```

---

### Task 9: Activation screen, trial banner, and About panel

**Files:**
- Create: `src/components/Activation/ActivationScreen.tsx`
- Create: `src/components/Activation/ActivationScreen.css`
- Create: `src/components/Activation/TrialBanner.tsx`
- Modify: `src/App.tsx`
- Modify: `src/App.css`
- Modify: `src/components/Settings/AboutSettingsPage.tsx`

**Interfaces:**
- Consumes: `useLicenseStore` (Task 8), `isLocked`, `trialBannerText`, `licenseSummary`, `PURCHASE_URL` (Task 8), `getRecentWorkspaces` (existing in `tauriApi.ts`).
- Produces: no exported logic. These components are presentation over Task 8's tested functions.

There are no tests in this task: vitest runs in a `node` environment with no DOM and no `@testing-library/react`, so components cannot be rendered. Every decision these components make is already covered by `licenseView.test.ts`. Keep them free of logic — if a condition is worth testing, it belongs in `licenseView.ts`.

- [ ] **Step 1: Build the activation screen**

Create `src/components/Activation/ActivationScreen.tsx`:

```tsx
import { useState } from "react";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { BrandMark } from "../BrandMark";
import { useLicenseStore } from "../../stores/license";
import { PURCHASE_URL } from "../../lib/licenseView";
import { getRecentWorkspaces } from "../../lib/tauriApi";
import "./ActivationScreen.css";

export function ActivationScreen() {
  const [key, setKey] = useState("");
  const activating = useLicenseStore((s) => s.activating);
  const error = useLicenseStore((s) => s.error);
  const activate = useLicenseStore((s) => s.activate);

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    await activate(key);
  };

  const openWorkspaceFolder = async () => {
    const recents = await getRecentWorkspaces();
    const newest = recents[0];
    if (newest) await revealItemInDir(newest.path);
  };

  return (
    <main className="activation" aria-labelledby="activation-heading">
      <div className="activation__panel">
        <BrandMark size={44} withWordmark />

        <h1 id="activation-heading" className="activation__heading">Your trial has ended</h1>
        <p className="activation__body">
          Enter your licence key to carry on using Foldown. One key, every future version.
        </p>

        <form className="activation__form" onSubmit={submit}>
          <label className="activation__label" htmlFor="activation-key">Licence key</label>
          <input
            id="activation-key"
            className="activation__input"
            value={key}
            onChange={(event) => setKey(event.target.value)}
            placeholder="FOLD-XXXXX-XXXXX-XXXXX"
            spellCheck={false}
            autoComplete="off"
            autoFocus
          />
          {error ? <p className="activation__error" role="alert">{error}</p> : null}
          <button className="activation__submit" type="submit" disabled={activating}>
            {activating ? "Checking…" : "Activate Foldown"}
          </button>
        </form>

        <div className="activation__actions">
          <button type="button" className="activation__link" onClick={() => void openUrl(PURCHASE_URL)}>
            Buy a licence
          </button>
          <button type="button" className="activation__link" onClick={() => void openWorkspaceFolder()}>
            Open workspace folder
          </button>
        </div>
      </div>
    </main>
  );
}
```

The **Open workspace folder** button must not render when there is no recent
workspace to open, or it becomes a dead control. Load the newest recent on
mount and render conditionally — replace the `openWorkspaceFolder` function and
that button with:

```tsx
  const [recentPath, setRecentPath] = useState<string | null>(null);

  useEffect(() => {
    let isMounted = true;
    void getRecentWorkspaces()
      .then((recents) => {
        const newest = recents.find((entry) => entry.available);
        if (isMounted) setRecentPath(newest?.path ?? null);
      })
      .catch(() => {
        if (isMounted) setRecentPath(null);
      });
    return () => {
      isMounted = false;
    };
  }, []);
```

and render the button only when a path exists:

```tsx
  {recentPath ? (
    <button type="button" className="activation__link" onClick={() => void revealItemInDir(recentPath)}>
      Open workspace folder
    </button>
  ) : null}
```

This needs `useEffect` added to the `react` import. `RecentWorkspace` carries an
`available` flag, so filtering on it avoids offering a folder that has since
been deleted or unmounted.

- [ ] **Step 2: Style the screen**

First add an error colour to `src/styles/theme.css`, since the palette is
deliberately monochrome and has none. Add `--color-danger: #b42318;` to the
`:root` block, and `--color-danger: #f97066;` to **both** the
`@media (prefers-color-scheme: dark)` block and the explicit dark block.

Then create `src/components/Activation/ActivationScreen.css`. The available
variables are exactly `--color-bg`, `--color-bg-elevated`, `--color-text`,
`--color-text-muted`, `--color-border`, `--color-badge-fill`,
`--color-badge-glyph`, `--color-selection`, `--color-selection-border`,
`--font-sans`, `--font-mono`, and the `--color-danger` just added. Introduce no
colour literals of your own:

```css
.activation {
  display: grid;
  place-items: center;
  min-height: 100vh;
  padding: 24px;
  background: var(--color-bg);
  color: var(--color-text);
}

.activation__panel {
  display: flex;
  flex-direction: column;
  gap: 16px;
  width: min(420px, 100%);
  padding: 32px;
  border: 1px solid var(--color-border);
  border-radius: 12px;
  background: var(--color-bg-elevated);
}

.activation__heading { margin: 8px 0 0; font-size: 1.25rem; }
.activation__body { margin: 0; color: var(--color-text-muted); line-height: 1.5; }
.activation__form { display: flex; flex-direction: column; gap: 8px; }
.activation__label { font-size: 0.85rem; color: var(--color-text-muted); }

.activation__input {
  padding: 10px 12px;
  border: 1px solid var(--color-border);
  border-radius: 6px;
  background: var(--color-bg);
  color: var(--color-text);
  font-family: var(--font-mono);
  letter-spacing: 0.04em;
}

.activation__error { margin: 0; color: var(--color-danger); font-size: 0.85rem; }

.activation__submit {
  padding: 10px 14px;
  border: none;
  border-radius: 6px;
  background: var(--color-badge-fill);
  color: var(--color-badge-glyph);
  font-weight: 600;
  cursor: pointer;
}

.activation__submit:disabled { opacity: 0.6; cursor: default; }

.activation__actions { display: flex; justify-content: space-between; gap: 12px; }

.activation__link {
  border: none;
  background: none;
  padding: 0;
  color: var(--color-text);
  cursor: pointer;
  font-size: 0.85rem;
  text-decoration: underline;
}
```

- [ ] **Step 3: Build the trial banner**

Create `src/components/Activation/TrialBanner.tsx`:

```tsx
import { openUrl } from "@tauri-apps/plugin-opener";
import { useLicenseStore } from "../../stores/license";
import { PURCHASE_URL, trialBannerText } from "../../lib/licenseView";

export function TrialBanner() {
  const state = useLicenseStore((s) => s.state);
  const text = trialBannerText(state);
  if (!text) return null;

  return (
    <div className="trial-banner" role="status">
      <span>{text}</span>
      <button type="button" className="trial-banner__link" onClick={() => void openUrl(PURCHASE_URL)}>
        Buy a licence
      </button>
    </div>
  );
}
```

Add matching `.trial-banner` and `.trial-banner__link` rules to `src/App.css`, following the conventions already in that file.

- [ ] **Step 4: Wire both into the app shell**

In `src/App.tsx`:

Add the imports:

```tsx
import { ActivationScreen } from "./components/Activation/ActivationScreen";
import { TrialBanner } from "./components/Activation/TrialBanner";
import { useLicenseStore } from "./stores/license";
import { isLocked } from "./lib/licenseView";
```

Inside `App()`, alongside the other store hooks:

```tsx
const licenseState = useLicenseStore((s) => s.state);
const initLicense = useLicenseStore((s) => s.init);
```

In the existing startup `useEffect`, call `initLicense()` **first**, before `init()`, so the lock decision is made before a workspace loads:

```tsx
useEffect(() => {
  (async () => {
    await initLicense();
    await init();
    await initSettings();
    const pending = await takePendingOpen();
    if (pending) await openExternalFile(pending);
  })();
}, [init, initSettings, initLicense]);
```

Immediately before the component's main `return`, add the lock:

```tsx
if (isLocked(licenseState)) return <ActivationScreen />;
```

Render `<TrialBanner />` as the first child inside the main app shell element.

- [ ] **Step 5: Add the About page licence panel**

In `src/components/Settings/AboutSettingsPage.tsx`, add the imports:

```tsx
import { useLicenseStore } from "../../stores/license";
import { licenseSummary, PURCHASE_URL } from "../../lib/licenseView";
```

Read the state inside the component:

```tsx
const licenseState = useLicenseStore((s) => s.state);
```

Add a new section after the existing `settings-modal__about-metadata` list:

```tsx
<div className="settings-modal__section">
  <h3 className="settings-modal__page-heading">Licence</h3>
  <p>{licenseSummary(licenseState)}</p>
  {licenseState?.kind !== "licensed" ? (
    <button type="button" onClick={() => void openUrl(PURCHASE_URL)}>Buy a licence</button>
  ) : null}
</div>
```

`openUrl` is already imported in this file.

- [ ] **Step 6: Verify build and tests**

Run: `npm test && npm run build`
Expected: all tests pass, TypeScript compiles clean.

- [ ] **Step 7: Smoke test the real application**

Run: `npm run tauri dev`

Verify by hand:
1. On a clean machine state the app opens normally and no banner appears.
2. Set the `ui_state` registry value, the ProgramData `.state` file, and the credential to a `first_run` 13 days ago; relaunch; the trial banner appears reading "1 day left in your Foldown trial".
3. Set `first_run` to 20 days ago; relaunch; the activation screen appears and **Open workspace folder** opens Explorer.
4. Generate a key with `foldown-keygen` using the private key matching the compiled-in `PUBLIC_KEY`, paste it, and confirm the app unlocks and stays unlocked after a restart.
5. Confirm saving a file fails with the licence message while expired — temporarily call `save_file` from the devtools console via `window.__TAURI__.core.invoke`.

- [ ] **Step 8: Commit**

```bash
git add src/components/Activation src/App.tsx src/App.css src/components/Settings/AboutSettingsPage.tsx
git commit -m "feat(licensing): add activation screen, trial banner, and About licence panel"
```

---

### Task 10: Licence, packaging, and documentation changes

**Files:**
- Create: `LICENSE-MIT-1.4.0.md`
- Modify: `LICENSE.md`
- Modify: `package.json`
- Modify: `README.md`

**Interfaces:**
- Consumes: nothing.
- Produces: nothing consumed by other tasks. This task is last because it is the only irreversible, outward-facing one.

- [ ] **Step 1: Preserve the MIT history**

```bash
git mv LICENSE.md LICENSE-MIT-1.4.0.md
```

Add this note at the top of `LICENSE-MIT-1.4.0.md`:

```markdown
> Foldown 1.4.0 and every earlier version were released under the MIT licence
> reproduced below. That grant is perpetual and irrevocable for those versions.
> Foldown 1.5.0 and later are released under the terms in `LICENSE.md`.
```

- [ ] **Step 2: Write the new licence**

Create `LICENSE.md`:

```markdown
# Foldown End User Licence Agreement

Copyright (c) 2026 Zeeka Ltd. All rights reserved.

This licence governs Foldown version 1.5.0 and later. Versions up to and
including 1.4.0 remain available under the MIT licence in
`LICENSE-MIT-1.4.0.md`.

## Trial

You may evaluate Foldown without charge for 14 days from first launch. After
that period a licence key is required to continue using the software.

## Grant

On purchase of a licence key, Zeeka Ltd grants you a perpetual, non-exclusive,
non-transferable licence to install and use Foldown on computers you own or
control, for personal or commercial purposes. The licence covers all current
and future versions of Foldown.

## Restrictions

You may not redistribute, resell, sublicense, or publish Foldown or any
licence key. You may not remove or circumvent the licensing mechanism, nor
distribute any build or tool intended to do so. You may not decompile or
reverse engineer the software except to the extent that right cannot lawfully
be excluded.

## Your content

Foldown stores your documents as files on your own computer. Zeeka Ltd claims
no rights over them and receives no copy of them. Foldown makes no network
request for licensing at any time.

## Warranty and liability

The software is provided "as is", without warranty of any kind, express or
implied. To the maximum extent permitted by law, Zeeka Ltd shall not be liable
for any claim, damages, or other liability arising from the software or its
use. Nothing in this licence excludes liability that cannot lawfully be
excluded.

## Refunds

A licence may be refunded within 30 days of purchase on request to
sales@foldown.app.

## Governing law

This licence is governed by the laws of England and Wales.

Foldown names, logos, and other trademarks remain the property of Zeeka Ltd.
```

Replace `sales@foldown.app` with the real support address before release.

- [ ] **Step 3: Update package metadata**

In `package.json`, set `"private": true` and remove `"open-source"` from the `keywords` array. Leave every other field unchanged.

- [ ] **Step 4: Update the README**

In `README.md`, replace any description of Foldown as open-source or MIT-licensed with a short section placed immediately after the introduction:

```markdown
## Licensing

Foldown is commercial software with a 14-day free trial. After the trial a
licence key is required. One purchase covers every current and future version,
and activation is entirely offline — Foldown never contacts a licensing server.

Versions up to and including 1.4.0 were released under the MIT licence and
remain available under those terms; see `LICENSE-MIT-1.4.0.md`.
```

Remove any "Contributing" section that invites code contributions under MIT, or rewrite it to cover bug reports only. Check `CONTRIBUTING.md` for the same and update it to match.

- [ ] **Step 5: Verify nothing references the old licence**

Run: `grep -rn "MIT" README.md CONTRIBUTING.md package.json SECURITY.md`
Expected: the only remaining references describe 1.4.0 and earlier as historical.

- [ ] **Step 6: Commit**

```bash
git add LICENSE.md LICENSE-MIT-1.4.0.md package.json README.md CONTRIBUTING.md
git commit -m "docs: relicense 1.5.0 onward as commercial software with a 14-day trial"
```

---

## Release checklist

These steps are performed once, by hand, outside the task sequence. Each is a
real blocker for shipping 1.5.0.

- [ ] Run `cargo run -p foldown-keygen -- genkey` on a trusted machine. Store the private key in a password manager with no cloud sync to a shared account.
- [ ] Paste the generated public key into `PUBLIC_KEY` in `src-tauri/src/licensing/key.rs`, replacing the all-zero placeholder. **The licensing system is inert until this is done** — the zero key rejects every licence, including genuine ones.
- [ ] Replace `PURCHASE_URL` in `src/lib/licenseView.ts` with the live Stripe Payment Link.
- [ ] Replace the refund contact address in `LICENSE.md` with the real support address.
- [ ] Create the Stripe Payment Link and confirm the receipt email tells the customer their key arrives separately, by hand, within one business day.
- [ ] Confirm VAT position for UK and EU digital sales with an accountant. Stripe is not a merchant of record; registration and remittance are Zeeka Ltd's responsibility.
- [ ] Decide whether the public GitHub repository is archived at the `v1.4.0` tag or made private. Archiving is the honest option — the MIT grant on that code is irrevocable either way.
- [ ] Bump `version` to `1.5.0` in `package.json` and `src-tauri/Cargo.toml`, and write release notes.
- [ ] Run `npm run tauri build` and install the produced MSI on a machine that has never run Foldown. Confirm a full 14-day trial starts, then confirm the real purchased key activates it.

## Known limitations

Recorded deliberately so nobody rediscovers them as bugs.

- **Command gating is verified by source inspection, not execution.** Tauri's `State` injection makes per-command runtime tests disproportionately expensive, so `licensing/coverage.rs` asserts that each gated command's source contains a `require_active` call. This catches the realistic regression — a new command added without a gate — but would not catch a `require_active()` whose result is discarded. Reviewers should check that the call uses `?`.
- **The trial is defeatable by a determined user.** Three markers beat casual reinstallation, not Regedit plus Process Monitor. This was an accepted trade-off, not an oversight.
- **A leaked key cannot be revoked.** The `KEY_VERSION` byte is the only remedy and it invalidates every key of that version at once, requiring re-issue to genuine customers from purchase records.
- **Frontend components have no automated tests.** The project's vitest setup runs `.test.ts` only, in a `node` environment, with no DOM library. All testable logic lives in `licenseView.ts`; components are kept free of decisions.
