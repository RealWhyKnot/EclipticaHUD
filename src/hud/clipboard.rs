#[cfg(not(test))]
use std::ffi::c_void;

#[cfg(not(test))]
const CF_UNICODETEXT: u32 = 13;
#[cfg(not(test))]
const GMEM_MOVEABLE: u32 = 0x0002;

#[cfg(not(test))]
#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(hwnd_new_owner: *mut c_void) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
    fn CloseClipboard() -> i32;
}

#[cfg(not(test))]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    fn GlobalLock(memory: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(memory: *mut c_void) -> i32;
    fn GlobalFree(memory: *mut c_void) -> *mut c_void;
}

#[cfg(not(test))]
struct ClipboardGuard;

#[cfg(not(test))]
impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        // SAFETY: `ClipboardGuard` is only constructed after `OpenClipboard` succeeds.
        unsafe {
            CloseClipboard();
        }
    }
}

fn encode_utf16_nul(text: &str) -> Vec<u16> {
    let mut normalized = String::with_capacity(text.len() + 16);
    let mut previous_was_cr = false;
    for character in text.chars() {
        if character == '\n' && !previous_was_cr {
            normalized.push('\r');
        }
        normalized.push(character);
        previous_was_cr = character == '\r';
    }
    normalized
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

pub(crate) fn copy_text(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    #[cfg(test)]
    {
        !encode_utf16_nul(text).is_empty()
    }
    #[cfg(not(test))]
    {
        write_clipboard(text)
    }
}

#[cfg(not(test))]
fn write_clipboard(text: &str) -> bool {
    let wide = encode_utf16_nul(text);
    let Some(byte_len) = wide.len().checked_mul(std::mem::size_of::<u16>()) else {
        return false;
    };
    // SAFETY: Passing a null HWND opens the clipboard associated with the current task.
    if unsafe { OpenClipboard(std::ptr::null_mut()) } == 0 {
        return false;
    }
    let _guard = ClipboardGuard;
    // SAFETY: Clipboard is open and owned by this thread while `_guard` is alive.
    if unsafe { EmptyClipboard() } == 0 {
        return false;
    }
    // SAFETY: `GMEM_MOVEABLE` allocation of `byte_len` bytes returns null on failure or a valid HGLOBAL.
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, byte_len) };
    if memory.is_null() {
        return false;
    }
    // SAFETY: `memory` is a valid moveable global handle allocated above.
    let locked = unsafe { GlobalLock(memory) };
    if locked.is_null() {
        // SAFETY: `memory` was not transferred to the clipboard and must be freed on error.
        unsafe {
            GlobalFree(memory);
        }
        return false;
    }
    // SAFETY: `locked` points to `byte_len` writable bytes matching `wide.len()` u16 elements.
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), locked.cast::<u16>(), wide.len());
        GlobalUnlock(memory);
    }
    // SAFETY: `memory` is unlocked, moveable, NUL-terminated UTF-16, and the clipboard is open.
    let placed = unsafe { SetClipboardData(CF_UNICODETEXT, memory) };
    if placed.is_null() {
        // SAFETY: `SetClipboardData` failed, so we still own `memory` and must free it.
        unsafe {
            GlobalFree(memory);
        }
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_crlf_and_unicode_with_nul_terminator() {
        let encoded = encode_utf16_nul("line1\nline2\r\n日本語");
        assert_eq!(encoded.last(), Some(&0));
        let decoded = String::from_utf16(&encoded[..encoded.len() - 1]).expect("valid utf-16");
        assert_eq!(decoded, "line1\r\nline2\r\n日本語");
    }

    #[test]
    fn empty_text_is_rejected() {
        assert!(!copy_text(""));
        assert!(copy_text("Ha'kli - Kill"));
    }
}
