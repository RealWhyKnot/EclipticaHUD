use super::tracks::{self, Track};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

pub(crate) struct Status {
    is_track_failing: AtomicBool,
    is_device_failing: AtomicBool,
    is_loading: AtomicBool,
    has_played: AtomicBool,
    follow_up_track_index: AtomicUsize,
    failed_track_index: AtomicUsize,
    cache_bytes: AtomicU64,
}

impl Default for Status {
    fn default() -> Self {
        Status {
            is_track_failing: AtomicBool::new(false),
            is_device_failing: AtomicBool::new(false),
            is_loading: AtomicBool::new(false),
            has_played: AtomicBool::new(false),
            follow_up_track_index: AtomicUsize::new(usize::MAX),
            failed_track_index: AtomicUsize::new(usize::MAX),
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
        let index = track
            .and_then(|value| tracks::index_of(value.id))
            .unwrap_or(usize::MAX);
        self.follow_up_track_index.store(index, Ordering::Relaxed);
    }

    pub(crate) fn follow_up_track_id(&self) -> Option<&'static str> {
        let index = self.follow_up_track_index.load(Ordering::Relaxed);
        if index == usize::MAX {
            None
        } else {
            tracks::id_by_index(index)
        }
    }

    pub(crate) fn set_failed_track(&self, track: Option<Track>) {
        let index = track
            .and_then(|value| tracks::index_of(value.id))
            .unwrap_or(usize::MAX);
        self.failed_track_index.store(index, Ordering::Relaxed);
    }

    pub(crate) fn take_failed_track_id(&self) -> Option<&'static str> {
        let index = self.failed_track_index.swap(usize::MAX, Ordering::Relaxed);
        if index == usize::MAX {
            None
        } else {
            tracks::id_by_index(index)
        }
    }

    pub(crate) fn set_cache_bytes(&self, bytes: u64) {
        self.cache_bytes.store(bytes, Ordering::Relaxed);
    }

    pub(crate) fn cache_bytes(&self) -> u64 {
        self.cache_bytes.load(Ordering::Relaxed)
    }
}
