use super::tracks::{Track, VideoId};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub(crate) struct Status {
    is_track_failing: AtomicBool,
    is_device_failing: AtomicBool,
    is_loading: AtomicBool,
    has_played: AtomicBool,
    follow_up_track: Mutex<Option<VideoId>>,
    failed_track: Mutex<Option<VideoId>>,
    cache_bytes: AtomicU64,
}

impl Default for Status {
    fn default() -> Self {
        Status {
            is_track_failing: AtomicBool::new(false),
            is_device_failing: AtomicBool::new(false),
            is_loading: AtomicBool::new(false),
            has_played: AtomicBool::new(false),
            follow_up_track: Mutex::new(None),
            failed_track: Mutex::new(None),
            cache_bytes: AtomicU64::new(0),
        }
    }
}

impl Status {
    pub(crate) fn set_track_failing(&self, is_failing: bool) {
        self.is_track_failing.store(is_failing, Ordering::Relaxed);
    }

    pub(crate) fn is_track_failing(&self) -> bool {
        self.is_track_failing.load(Ordering::Relaxed)
    }

    pub(crate) fn set_device_failing(&self, is_failing: bool) {
        self.is_device_failing.store(is_failing, Ordering::Relaxed);
    }

    pub(crate) fn is_device_failing(&self) -> bool {
        self.is_device_failing.load(Ordering::Relaxed)
    }

    pub(crate) fn is_failing(&self) -> bool {
        self.is_track_failing() || self.is_device_failing()
    }

    pub(crate) fn set_loading(&self, is_loading: bool) {
        self.is_loading.store(is_loading, Ordering::Relaxed);
    }

    pub(crate) fn is_loading(&self) -> bool {
        self.is_loading.load(Ordering::Relaxed)
    }

    pub(crate) fn set_played(&self) {
        self.has_played.store(true, Ordering::Relaxed);
    }

    pub(crate) fn has_played(&self) -> bool {
        self.has_played.load(Ordering::Relaxed)
    }

    pub(crate) fn set_follow_up_track(&self, track: Option<Track>) {
        if let Ok(mut guard) = self.follow_up_track.lock() {
            *guard = track.map(|value| value.id);
        }
    }

    pub(crate) fn follow_up_track_id(&self) -> Option<VideoId> {
        self.follow_up_track.lock().ok().and_then(|guard| *guard)
    }

    pub(crate) fn set_failed_track(&self, track: Option<Track>) {
        if let Ok(mut guard) = self.failed_track.lock() {
            *guard = track.map(|value| value.id);
        }
    }

    pub(crate) fn take_failed_track_id(&self) -> Option<VideoId> {
        self.failed_track
            .lock()
            .ok()
            .and_then(|mut guard| guard.take())
    }

    pub(crate) fn set_cache_bytes(&self, bytes: u64) {
        self.cache_bytes.store(bytes, Ordering::Relaxed);
    }

    pub(crate) fn cache_bytes(&self) -> u64 {
        self.cache_bytes.load(Ordering::Relaxed)
    }
}
