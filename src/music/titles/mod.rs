use super::catalog;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrackOrigin {
    Original,
    Added,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TrackInfo {
    pub title: Arc<str>,
    pub artist: Arc<str>,
    pub origin: TrackOrigin,
    origin_note: Arc<str>,
}

impl TrackInfo {
    pub(crate) fn from_parts(
        title: &str,
        artist: &str,
        origin: TrackOrigin,
        origin_note: &str,
    ) -> TrackInfo {
        TrackInfo {
            title: Arc::from(title),
            artist: Arc::from(artist),
            origin,
            origin_note: Arc::from(origin_note),
        }
    }

    pub(crate) fn origin_summary(&self) -> &str {
        &self.origin_note
    }
}

pub(crate) fn track_info(id: &str) -> Option<TrackInfo> {
    catalog::snapshot().track_info(id)
}

#[cfg(test)]
mod tests {
    use super::super::tracks::StageTier;
    use super::*;

    #[test]
    fn every_catalog_track_has_title_artist_and_origin() {
        let cat = catalog::snapshot();
        let all_ids = cat.all_ids();
        assert_eq!(all_ids.len(), cat.metadata_count());
        let mut original_count = 0usize;
        let mut added_count = 0usize;
        for track_id in all_ids {
            let info = track_info(track_id.as_str()).expect("every track has title metadata");
            assert!(!info.title.is_empty(), "{track_id} title empty");
            assert!(!info.artist.is_empty(), "{track_id} artist empty");
            match info.origin {
                TrackOrigin::Original => {
                    original_count += 1;
                    assert_eq!(info.origin_summary(), "Original OST");
                }
                TrackOrigin::Added => {
                    added_count += 1;
                    assert!(info.origin_summary().starts_with("Added"));
                }
            }
        }
        assert_eq!(original_count, 69);
        assert_eq!(added_count, 60);
        assert_eq!(track_info("nonexistent"), None);
    }

    #[test]
    fn redone_stage_playlists_never_collide_with_boss_composers_or_nier_outside_copied_city() {
        const EXTRA_FORBIDDEN_STAGE_ARTISTS: &[&str] = &["Toby Fox"];
        const NIER_ARTISTS: &[&str] = &["Keigo Hoashi", "Keiichi Okabe"];

        let cat = catalog::snapshot();
        let boss_artists: std::collections::HashSet<Arc<str>> = cat
            .boss_tracks()
            .filter_map(|track| cat.track_info(track.id.as_str()).map(|info| info.artist))
            .collect();

        for track in cat.redone_stage_tracks() {
            let info = cat
                .track_info(track.id.as_str())
                .expect("redone track metadata");
            let is_copied_city_nier = NIER_ARTISTS.contains(&info.artist.as_ref());
            assert!(
                (!boss_artists.contains(&info.artist) || is_copied_city_nier)
                    && !EXTRA_FORBIDDEN_STAGE_ARTISTS.contains(&info.artist.as_ref()),
                "redone stage track {} ({} - {}) collides with a boss composer",
                track.id,
                info.title,
                info.artist
            );
        }

        for stage_key in &cat.stage_order {
            for tier in StageTier::ALL {
                for track in cat.stage_tracks(stage_key, tier) {
                    let info = cat
                        .track_info(track.id.as_str())
                        .expect("stage track metadata");
                    if info.origin == TrackOrigin::Original {
                        continue;
                    }
                    let is_copied_city_nier =
                        stage_key == "copiedcity" && NIER_ARTISTS.contains(&info.artist.as_ref());
                    assert!(
                        (!boss_artists.contains(&info.artist) || is_copied_city_nier)
                            && !EXTRA_FORBIDDEN_STAGE_ARTISTS.contains(&info.artist.as_ref()),
                        "{stage_key} {tier:?} added track {} ({} - {}) collides with a boss composer",
                        track.id,
                        info.title,
                        info.artist
                    );
                    if NIER_ARTISTS.contains(&info.artist.as_ref()) {
                        assert_eq!(
                            stage_key, "copiedcity",
                            "NieR track {} ({}) should only play in Copied City",
                            track.id, info.title
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn added_stage_and_boss_provenance_are_distinct() {
        let original = track_info("Okh-AFhiMaY").expect("original stage");
        assert_eq!(original.origin, TrackOrigin::Original);
        assert_eq!(original.origin_summary(), "Original OST");

        let added_stage = track_info("bwsRRx69mOE").expect("copied city");
        assert_eq!(added_stage.origin, TrackOrigin::Added);
        assert_eq!(added_stage.origin_summary(), "Added for Copied City");

        let added_late = track_info("GGhZsiRCvYc").expect("nightmare king");
        assert_eq!(added_late.origin, TrackOrigin::Added);
        assert_eq!(added_late.origin_summary(), "Added for Hallow (Late)");

        let added_boss = track_info("aCu93MKq7ec").expect("contact with you");
        assert_eq!(added_boss.origin, TrackOrigin::Added);
        assert_eq!(added_boss.origin_summary(), "Added boss theme");
    }
}
