use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::NonNull;
use windows_sys::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows_sys::core::HRESULT;

#[repr(C)]
pub(super) struct UnknownVt {
    pub query: usize,
    pub add_ref: usize,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hr(pub HRESULT);

impl std::fmt::Display for Hr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "0x{:08x}", self.0.cast_unsigned())
    }
}

pub(super) fn check(hr: HRESULT) -> Result<(), Hr> {
    if hr < 0 { Err(Hr(hr)) } else { Ok(()) }
}

pub(super) struct Ptr<V> {
    raw: NonNull<c_void>,
    vt: PhantomData<V>,
}

impl<V> Ptr<V> {
    pub(super) unsafe fn from_raw(raw: *mut c_void) -> Option<Ptr<V>> {
        NonNull::new(raw).map(|raw| Ptr {
            raw,
            vt: PhantomData,
        })
    }

    pub(super) fn raw(&self) -> *mut c_void {
        self.raw.as_ptr()
    }

    pub(super) fn vt(&self) -> &V {
        // SAFETY: `from_raw` only wraps live COM pointers whose first field points at a vtable laid out as `V`.
        unsafe { &**self.raw.as_ptr().cast::<*const V>() }
    }
}

impl<V> Drop for Ptr<V> {
    fn drop(&mut self) {
        // SAFETY: every COM vtable starts with IUnknown, and this value owns one reference that it releases once.
        unsafe {
            let vt = &**self.raw.as_ptr().cast::<*const UnknownVt>();
            (vt.release)(self.raw.as_ptr());
        }
    }
}

pub(super) fn out<V>(hr: HRESULT, raw: *mut c_void) -> Result<Ptr<V>, Hr> {
    check(hr)?;
    // SAFETY: the call succeeded, so `raw` is null or a live interface pointer of the requested type.
    unsafe { Ptr::from_raw(raw) }.ok_or(Hr(hr))
}

pub(super) struct Apartment(bool);

impl Apartment {
    pub(super) fn enter() -> Apartment {
        // SAFETY: CoInitializeEx takes a null reserved pointer and is balanced by CoUninitialize in Drop on success.
        let hr =
            unsafe { CoInitializeEx(std::ptr::null(), crate::num::to_u32(COINIT_MULTITHREADED)) };
        Apartment(hr >= 0)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: this thread's CoInitializeEx succeeded, so one CoUninitialize balances it.
            unsafe { CoUninitialize() };
        }
    }
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
