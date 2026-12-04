use super::{random, sha256};
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(directory) = path.parent()
        && !directory.as_os_str().is_empty()
    {
        std::fs::create_dir_all(directory)?;
    }
    let file_name = path
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("data");
    let serial = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_name = format!(".{file_name}.{}.{serial}.tmp", std::process::id());
    let temp_path = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(temp_name),
        _ => PathBuf::from(temp_name),
    };
    let write_result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temp_path)?;
        file.write_all(bytes)?;
        file.sync_data()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error);
    }
    let source: Vec<u16> = temp_path.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: `source` and `destination` are NUL-terminated UTF-16 buffers that outlive the call.
    let moved = unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if moved == 0 {
        let error = std::io::Error::last_os_error();
        let _ = std::fs::remove_file(&temp_path);
        return Err(error);
    }
    Ok(())
}

pub(super) fn key() -> &'static [u8; 32] {
    static KEY: OnceLock<[u8; 32]> = OnceLock::new();
    KEY.get_or_init(|| {
        if cfg!(test) {
            [0x42; 32]
        } else {
            let path = std::env::var_os("APPDATA")
                .map(|base| PathBuf::from(base).join("EclipticaHUD").join("relay.key"));
            load_or_make_key(path.as_deref(), fresh_key)
        }
    })
}

pub(crate) fn load_or_make_key(path: Option<&Path>, fresh: impl FnOnce() -> [u8; 32]) -> [u8; 32] {
    if let Some(key) = path
        .and_then(|key_path| std::fs::read_to_string(key_path).ok())
        .and_then(|text| key_from_hex(&text))
    {
        return key;
    }
    let key = fresh();
    if let Some(key_path) = path {
        let _ = write_atomic(key_path, sha256::hex(&key).as_bytes());
    }
    key
}

pub(crate) fn key_from_hex(text: &str) -> Option<[u8; 32]> {
    let bytes = text.trim().as_bytes();
    if bytes.len() != 64 || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut out = [0u8; 32];
    for (index, pair) in bytes.chunks(2).enumerate() {
        let pair_text = std::str::from_utf8(pair).ok()?;
        out[index] = u8::from_str_radix(pair_text, 16).ok()?;
    }
    Some(out)
}

fn fresh_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    // SAFETY: the buffer pointer and length describe `key`, which outlives the call.
    let is_ok = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            key.as_mut_ptr(),
            crate::numeric::to_u32(key.len()),
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } >= 0;
    if is_ok {
        key
    } else {
        let seed: Vec<u8> = (0..8).flat_map(|_| random().to_le_bytes()).collect();
        sha256::sha256(&[&seed])
    }
}
