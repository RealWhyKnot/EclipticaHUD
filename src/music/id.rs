use std::fmt;

pub(crate) const MAX_TRACK_ID_LEN: usize = 32;
pub(crate) const YOUTUBE_ID_LEN: usize = 11;

pub(crate) const fn is_valid_id_bytes(bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.len() > MAX_TRACK_ID_LEN {
        return false;
    }
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let allowed = byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
        if !allowed {
            return false;
        }
        index += 1;
    }
    true
}

pub(crate) const fn is_youtube_id_bytes(bytes: &[u8]) -> bool {
    bytes.len() == YOUTUBE_ID_LEN && is_valid_id_bytes(bytes)
}

pub(crate) fn is_youtube_id(text: &str) -> bool {
    is_youtube_id_bytes(text.as_bytes())
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct VideoId {
    bytes: [u8; MAX_TRACK_ID_LEN],
    len: u8,
}

impl VideoId {
    #[cfg(test)]
    pub(crate) const fn new(text: &str) -> VideoId {
        let raw = text.as_bytes();
        assert!(is_valid_id_bytes(raw), "invalid track video id");
        let mut bytes = [0u8; MAX_TRACK_ID_LEN];
        let mut index = 0;
        let mut len = 0u8;
        while index < raw.len() {
            bytes[index] = raw[index];
            index += 1;
            len += 1;
        }
        VideoId { bytes, len }
    }

    pub(crate) fn parse(text: &str) -> Option<VideoId> {
        let raw = text.as_bytes();
        if !is_youtube_id_bytes(raw) {
            return None;
        }
        let len = u8::try_from(raw.len()).ok()?;
        let mut bytes = [0u8; MAX_TRACK_ID_LEN];
        bytes[..raw.len()].copy_from_slice(raw);
        Some(VideoId { bytes, len })
    }

    pub(crate) fn as_str(&self) -> &str {
        let slice = &self.bytes[..usize::from(self.len)];
        std::str::from_utf8(slice).unwrap_or("")
    }
}

impl AsRef<str> for VideoId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl std::ops::Deref for VideoId {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for VideoId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl fmt::Debug for VideoId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), formatter)
    }
}

impl PartialEq<str> for VideoId {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for VideoId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<VideoId> for &str {
    fn eq(&self, other: &VideoId) -> bool {
        *self == other.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_exact_11_char_track_ids() {
        let valid = VideoId::parse("aCu93MKq7ec").expect("valid id");
        assert_eq!(valid.as_str(), "aCu93MKq7ec");
        assert_eq!(valid, "aCu93MKq7ec");

        for bad in [
            "",
            "short",
            "too_long_track_id",
            "../secret11",
            "bad/id12345",
            "has space11",
            "dot.m4a1234",
        ] {
            assert!(VideoId::parse(bad).is_none(), "{bad}");
        }
    }
}
