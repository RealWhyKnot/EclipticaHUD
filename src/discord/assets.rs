use super::activity::Activity;
use super::ipc::ActivityReply;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};
use tracing::info;

const RECOVERY_DELAY: Duration = Duration::from_secs(4);
const BASE_COOLDOWN: Duration = Duration::from_secs(30);
const MAX_COOLDOWN: Duration = Duration::from_secs(120);
const MAX_MP_DROPS: u8 = 2;
const MAX_IN_FLIGHT: usize = 8;

#[derive(Clone, Debug)]
struct Cooldown {
    retry_at: Instant,
    streak: u32,
}

#[derive(Clone, Debug)]
struct SentSlot {
    source: String,
    sent: String,
}

#[derive(Clone, Debug)]
struct SentAssets {
    large: SentSlot,
    small: Option<SentSlot>,
}

fn is_external_url(asset: &str) -> bool {
    asset.starts_with("https://") || asset.starts_with("http://")
}

fn is_media_proxy(asset: &str) -> bool {
    asset.starts_with("mp:")
}

pub(super) struct AssetCache {
    resolved: HashMap<String, String>,
    cooldowns: HashMap<String, Cooldown>,
    in_flight: VecDeque<(u64, SentAssets)>,
    latest_nonce: Option<u64>,
    next_recovery: Option<Instant>,
    mp_enabled: bool,
    mp_drops: u8,
}

impl Default for AssetCache {
    fn default() -> AssetCache {
        AssetCache {
            resolved: HashMap::new(),
            cooldowns: HashMap::new(),
            in_flight: VecDeque::new(),
            latest_nonce: None,
            next_recovery: None,
            mp_enabled: true,
            mp_drops: 0,
        }
    }
}

impl AssetCache {
    pub(super) fn reset_connection(&mut self) {
        self.in_flight.clear();
        self.latest_nonce = None;
        self.next_recovery = None;
    }

    pub(super) fn pick_images(
        &self,
        activity: &Activity,
        now: Instant,
    ) -> (String, Option<String>) {
        let large = self.resolve_slot(&activity.large_image, &activity.large_fallback, now);
        let small = activity.small_image.as_deref().and_then(|source| {
            self.resolve_optional_slot(source, activity.small_fallback.as_deref(), now)
        });
        (large, small)
    }

    fn resolve_slot(&self, source: &str, fallback: &str, now: Instant) -> String {
        if !is_external_url(source) {
            return source.to_string();
        }
        if self.mp_enabled
            && let Some(cached) = self.resolved.get(source)
        {
            return cached.clone();
        }
        if self
            .cooldowns
            .get(source)
            .is_some_and(|cooldown| now < cooldown.retry_at)
        {
            return fallback.to_string();
        }
        source.to_string()
    }

    fn resolve_optional_slot(
        &self,
        source: &str,
        fallback: Option<&str>,
        now: Instant,
    ) -> Option<String> {
        if !is_external_url(source) {
            return Some(source.to_string());
        }
        if self.mp_enabled
            && let Some(cached) = self.resolved.get(source)
        {
            return Some(cached.clone());
        }
        if self
            .cooldowns
            .get(source)
            .is_some_and(|cooldown| now < cooldown.retry_at)
        {
            return fallback.map(str::to_string);
        }
        Some(source.to_string())
    }

    pub(super) fn record_sent(
        &mut self,
        nonce: u64,
        activity: &Activity,
        large_sent: &str,
        small_sent: Option<&str>,
    ) {
        self.next_recovery = None;
        self.latest_nonce = Some(nonce);
        if self.in_flight.len() >= MAX_IN_FLIGHT {
            self.in_flight.pop_front();
        }
        self.in_flight.push_back((
            nonce,
            SentAssets {
                large: SentSlot {
                    source: activity.large_image.clone(),
                    sent: large_sent.to_string(),
                },
                small: activity
                    .small_image
                    .as_ref()
                    .zip(small_sent)
                    .map(|(source, sent)| SentSlot {
                        source: source.clone(),
                        sent: sent.to_string(),
                    }),
            },
        ));
    }

    pub(super) fn on_reply(&mut self, reply: &ActivityReply, now: Instant) {
        let Some(nonce) = reply.nonce else {
            return;
        };
        let Some(position) = self.in_flight.iter().position(|(id, _)| *id == nonce) else {
            return;
        };
        let Some((_, sent)) = self.in_flight.remove(position) else {
            return;
        };
        let mut dropped = self.observe_slot(
            "large_image",
            &sent.large,
            reply.large_image.as_deref(),
            now,
        );
        if let Some(small) = &sent.small {
            dropped |= self.observe_slot("small_image", small, reply.small_image.as_deref(), now);
        }
        if dropped && self.latest_nonce == Some(nonce) {
            self.next_recovery = Some(now + RECOVERY_DELAY);
        }
    }

    fn observe_slot(
        &mut self,
        label: &str,
        slot: &SentSlot,
        returned: Option<&str>,
        now: Instant,
    ) -> bool {
        if !is_external_url(&slot.source) {
            return false;
        }
        if is_media_proxy(&slot.sent) {
            if returned.is_some() {
                self.mp_drops = 0;
                return false;
            }
            self.resolved.remove(&slot.source);
            self.mp_drops = self.mp_drops.saturating_add(1);
            if self.mp_drops >= MAX_MP_DROPS {
                self.mp_enabled = false;
                info!("discord rejected cached media-proxy {label}; falling back to source urls");
            } else {
                info!("discord dropped cached media-proxy {label}; retrying source url");
            }
            return true;
        }
        if !is_external_url(&slot.sent) {
            return false;
        }
        if let Some(proxy_id) = returned {
            if is_media_proxy(proxy_id) {
                self.resolved
                    .insert(slot.source.clone(), proxy_id.to_string());
            }
            self.cooldowns.remove(&slot.source);
            self.mp_drops = 0;
            return false;
        }
        let streak = self
            .cooldowns
            .get(&slot.source)
            .map_or(1, |cooldown| cooldown.streak.saturating_add(1));
        let shift = streak.saturating_sub(1).min(2);
        let delay = BASE_COOLDOWN
            .saturating_mul(1u32 << shift)
            .min(MAX_COOLDOWN);
        if streak == 1 {
            info!(
                "discord dropped external {label}; using fallback for {}s",
                delay.as_secs()
            );
        }
        self.cooldowns.insert(
            slot.source.clone(),
            Cooldown {
                retry_at: now + delay,
                streak,
            },
        );
        true
    }

    pub(super) fn recovery_ready(&self, now: Instant) -> bool {
        self.next_recovery.is_some_and(|when| now >= when)
    }

    pub(super) fn has_expired_cooldown(&self, activity: &Activity, now: Instant) -> bool {
        let large_expired = self
            .cooldowns
            .get(&activity.large_image)
            .is_some_and(|cooldown| now >= cooldown.retry_at);
        let small_expired = activity
            .small_image
            .as_ref()
            .and_then(|source| self.cooldowns.get(source))
            .is_some_and(|cooldown| now >= cooldown.retry_at);
        large_expired || small_expired
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_activity(large: &str, large_fallback: &str, small: Option<&str>) -> Activity {
        Activity {
            details: "Fighting Corus".to_string(),
            state: vec!["50 DPS".to_string()],
            since_key: Some(10),
            start: Some(1_800_000_000),
            large_image: large.to_string(),
            large_fallback: large_fallback.to_string(),
            large_text: "Corus".to_string(),
            small_image: small.map(str::to_string),
            small_fallback: Some("class_thaumaturge".to_string()),
            small_text: small.map(|_| "Thaumaturge".to_string()),
            location: None,
        }
    }

    #[test]
    fn caches_resolved_media_proxy_id_and_reuses_it() {
        let now = Instant::now();
        let url = "https://ecliptica.whyknot.dev/wiki-data/media/gmfuncflat3.webp";
        let mp = "mp:external/abc123/https/ecliptica.whyknot.dev/wiki-data/media/gmfuncflat3.webp";
        let activity = sample_activity(url, "logo", Some("class_thaumaturge"));
        let mut cache = AssetCache::default();

        let (large, small) = cache.pick_images(&activity, now);
        assert_eq!(large, url);
        assert_eq!(small.as_deref(), Some("class_thaumaturge"));
        cache.record_sent(1, &activity, &large, small.as_deref());

        cache.on_reply(
            &ActivityReply {
                nonce: Some(1),
                large_image: Some(mp.to_string()),
                small_image: Some("123456".to_string()),
            },
            now,
        );
        assert!(!cache.recovery_ready(now + RECOVERY_DELAY));

        let (reused_large, reused_small) =
            cache.pick_images(&activity, now + Duration::from_secs(15));
        assert_eq!(reused_large, mp);
        assert_eq!(reused_small.as_deref(), Some("class_thaumaturge"));
    }

    #[test]
    fn dropped_external_asset_falls_back_then_retries_after_cooldown() {
        let now = Instant::now();
        let url = "https://ecliptica.whyknot.dev/wiki-data/media/corus.webp";
        let mp = "mp:external/xyz/https/ecliptica.whyknot.dev/wiki-data/media/corus.webp";
        let activity = sample_activity(url, "boss_corus", Some("class_thaumaturge"));
        let mut cache = AssetCache::default();

        let (large, small) = cache.pick_images(&activity, now);
        assert_eq!(large, url);
        cache.record_sent(1, &activity, &large, small.as_deref());

        cache.on_reply(
            &ActivityReply {
                nonce: Some(1),
                large_image: None,
                small_image: Some("123456".to_string()),
            },
            now,
        );
        assert!(!cache.recovery_ready(now));
        assert!(cache.recovery_ready(now + RECOVERY_DELAY));

        let (fallback_large, _) = cache.pick_images(&activity, now + RECOVERY_DELAY);
        assert_eq!(fallback_large, "boss_corus");
        cache.record_sent(2, &activity, &fallback_large, small.as_deref());
        assert!(!cache.recovery_ready(now + RECOVERY_DELAY));
        assert!(!cache.has_expired_cooldown(&activity, now + Duration::from_secs(20)));

        let after_cooldown = now + BASE_COOLDOWN;
        assert!(cache.has_expired_cooldown(&activity, after_cooldown));
        let (retried_large, _) = cache.pick_images(&activity, after_cooldown);
        assert_eq!(retried_large, url);
        cache.record_sent(3, &activity, &retried_large, small.as_deref());
        cache.on_reply(
            &ActivityReply {
                nonce: Some(3),
                large_image: Some(mp.to_string()),
                small_image: Some("123456".to_string()),
            },
            after_cooldown,
        );
        assert!(!cache.has_expired_cooldown(&activity, after_cooldown));
        assert_eq!(cache.pick_images(&activity, after_cooldown).0, mp);
    }

    #[test]
    fn rejected_cached_mp_evicts_and_disables_after_repeated_drops() {
        let now = Instant::now();
        let url = "https://ecliptica.whyknot.dev/wiki-data/media/hallow.webp";
        let mp = "mp:external/hash/https/ecliptica.whyknot.dev/wiki-data/media/hallow.webp";
        let activity = sample_activity(url, "logo", None);
        let mut cache = AssetCache::default();

        cache.record_sent(1, &activity, url, None);
        cache.on_reply(
            &ActivityReply {
                nonce: Some(1),
                large_image: Some(mp.to_string()),
                small_image: None,
            },
            now,
        );
        assert_eq!(cache.pick_images(&activity, now).0, mp);

        cache.record_sent(2, &activity, mp, None);
        cache.on_reply(
            &ActivityReply {
                nonce: Some(2),
                large_image: None,
                small_image: None,
            },
            now,
        );
        assert!(cache.recovery_ready(now + RECOVERY_DELAY));
        assert_eq!(cache.pick_images(&activity, now + RECOVERY_DELAY).0, url);

        cache.record_sent(3, &activity, url, None);
        cache.on_reply(
            &ActivityReply {
                nonce: Some(3),
                large_image: Some(mp.to_string()),
                small_image: None,
            },
            now + Duration::from_secs(5),
        );
        assert_eq!(
            cache.pick_images(&activity, now + Duration::from_secs(5)).0,
            mp
        );

        cache.mp_drops = MAX_MP_DROPS - 1;
        cache.record_sent(4, &activity, mp, None);
        cache.on_reply(
            &ActivityReply {
                nonce: Some(4),
                large_image: None,
                small_image: None,
            },
            now + Duration::from_secs(6),
        );
        assert!(!cache.mp_enabled);
        assert_eq!(
            cache
                .pick_images(&activity, now + Duration::from_secs(10))
                .0,
            url
        );
    }

    #[test]
    fn out_of_order_reply_matches_original_nonce_and_skips_stale_recovery() {
        let now = Instant::now();
        let lobby_url = "https://ecliptica.whyknot.dev/wiki-data/media/beginning-lobby.webp";
        let stage_url = "https://ecliptica.whyknot.dev/wiki-data/media/balboa-ruins.webp";
        let lobby_mp =
            "mp:external/lobby/https/ecliptica.whyknot.dev/wiki-data/media/beginning-lobby.webp";
        let lobby = sample_activity(lobby_url, "logo", None);
        let stage = sample_activity(stage_url, "logo", None);
        let mut cache = AssetCache::default();

        cache.record_sent(1, &lobby, lobby_url, None);
        cache.record_sent(2, &stage, stage_url, None);

        cache.on_reply(
            &ActivityReply {
                nonce: Some(1),
                large_image: Some(lobby_mp.to_string()),
                small_image: None,
            },
            now,
        );
        assert_eq!(cache.pick_images(&lobby, now).0, lobby_mp);
        assert_eq!(cache.pick_images(&stage, now).0, stage_url);

        cache.record_sent(3, &lobby, lobby_url, None);
        cache.on_reply(
            &ActivityReply {
                nonce: Some(2),
                large_image: None,
                small_image: None,
            },
            now,
        );
        assert!(
            !cache.recovery_ready(now + RECOVERY_DELAY),
            "stale dropped reply must not force recovery over newer nonce"
        );
        assert_eq!(cache.pick_images(&stage, now).0, "logo");
    }
}
