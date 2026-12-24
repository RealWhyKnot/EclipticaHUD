mod stage;

use stage::STAGE_TITLES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrackOrigin {
    Original,
    Added,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrackInfo {
    pub title: &'static str,
    pub artist: &'static str,
    pub origin: TrackOrigin,
    origin_note: &'static str,
}

impl TrackInfo {
    pub(super) const fn original(title: &'static str, artist: &'static str) -> TrackInfo {
        TrackInfo {
            title,
            artist,
            origin: TrackOrigin::Original,
            origin_note: "Original OST",
        }
    }

    pub(super) const fn added_boss(title: &'static str, artist: &'static str) -> TrackInfo {
        TrackInfo {
            title,
            artist,
            origin: TrackOrigin::Added,
            origin_note: "Added boss theme",
        }
    }

    pub(super) const fn added_stage(
        title: &'static str,
        artist: &'static str,
        note: &'static str,
    ) -> TrackInfo {
        TrackInfo {
            title,
            artist,
            origin: TrackOrigin::Added,
            origin_note: note,
        }
    }

    pub(crate) const fn origin_summary(self) -> &'static str {
        self.origin_note
    }
}

const BOSS_TITLES: &[(&str, TrackInfo)] = &[
    (
        "wc1s_OhhMsc",
        TrackInfo::original("World's End (with chanting)", "Tea Common Shark"),
    ),
    (
        "FOrPd81RicU",
        TrackInfo::original("Rules of Nature", "Jamie Christopherson"),
    ),
    (
        "Sqhi0qWnftk",
        TrackInfo::original("KILL YOU", "Ecliptica OST"),
    ),
    (
        "UQVOQPBXiJM",
        TrackInfo::original("Sloprano", "Conker's Bad Fur Day"),
    ),
    (
        "5uA_RdV2_-E",
        TrackInfo::original("Second Rendez-Vous", "Glenn Main"),
    ),
    (
        "a2xDbnK65cc",
        TrackInfo::original("RAOKIMERATERESIA", "Xenoblade Chronicles X"),
    ),
    (
        "0bOUOCo6NLQ",
        TrackInfo::original("Моя голова винтом", "Kostromin"),
    ),
    (
        "4d6WNmJo--E",
        TrackInfo::original("Lightning to Heaven", "TETRA-FANG"),
    ),
    (
        "MeZ6ECW4tWk",
        TrackInfo::original("嗚呼、我が浪漫の道よ", "PelleK"),
    ),
    (
        "_ysPpT7-f4o",
        TrackInfo::original("No Devil Lived On", "Heaven Pierce Her"),
    ),
    (
        "XSwD3qXC0Do",
        TrackInfo::original("Combat Cocktail", "Consumer Softproducts"),
    ),
    (
        "oLhpO7cxEyI",
        TrackInfo::original("Veiled Knives I", "Go Younghwa"),
    ),
    (
        "tSSSxEuwvE4",
        TrackInfo::original("Bride of Despair II", "Go Younghwa"),
    ),
    (
        "eCf5RFjRy7M",
        TrackInfo::added_boss("Armor-Clad Faith", "Daisuke Ishiwatari"),
    ),
    (
        "pvy9km7g6fw",
        TrackInfo::added_boss("Bury the Light", "Casey Edwards"),
    ),
    (
        "L5q4uYj-gyg",
        TrackInfo::added_boss("Tenebre Rosso Sangue", "Keygen Church"),
    ),
    (
        "9E0xFvFCUTM",
        TrackInfo::added_boss("ORDER", "Heaven Pierce Her"),
    ),
    (
        "opvuEVpl_PM",
        TrackInfo::added_boss("Universal Collapse", "DM DOKURO"),
    ),
    (
        "fmuyHQHXlxA",
        TrackInfo::added_boss("God-Shattering Star (Rain)", "Takeru Kanazaki"),
    ),
    (
        "eICijnr1k_I",
        TrackInfo::original("Devil Trigger", "Casey Edwards"),
    ),
    (
        "8rEw9sCwo8E",
        TrackInfo::added_boss("Roar of the Jungle Dragon", "DM DOKURO"),
    ),
    (
        "6EMGkxH2PcY",
        TrackInfo::original("A Part Falling", "Heaven Pierce Her"),
    ),
    (
        "qtqRVmMvgps",
        TrackInfo::original("Dead Heat Pulse", "Heaven Pierce Her"),
    ),
    (
        "8nW-IPrzM1g",
        TrackInfo::original("The Vengeful One", "Disturbed"),
    ),
    (
        "j4xCb_OU_lM",
        TrackInfo::original("Blackwater Park", "Opeth"),
    ),
    (
        "gFaC-RJv_z8",
        TrackInfo::original("The Bishop of Lufford", "Arena"),
    ),
    (
        "kxrsAVfW4Nw",
        TrackInfo::original("The Call", "Beyond the Bridge"),
    ),
    ("FTRsxfE1WIU", TrackInfo::original("Alien Song", "Solaris")),
    (
        "WpY2nk_oN_c",
        TrackInfo::original("Arise from the Shadow", "Hiroyuki Sawano"),
    ),
    (
        "E-ioB0f0Ot0",
        TrackInfo::original("HOWL", "Hiroyuki Sawano"),
    ),
    (
        "Oj6m8sJfbdU",
        TrackInfo::original("The Voyage", "The Moody Blues"),
    ),
    (
        "X6y7BR5EcpA",
        TrackInfo::original("Berdly Battle", "Andy's Toy"),
    ),
    (
        "GKje6sxXszQ",
        TrackInfo::original("Canto IX Boss 4", "Limbus Company OST"),
    ),
    (
        "oKW7QUVavsE",
        TrackInfo::original("The Mastermind", "Jamie Christopherson"),
    ),
    (
        "KetDSVHQU7Y",
        TrackInfo::original("Might Makes Right", "Jamie Christopherson"),
    ),
    (
        "rOmD2CQGgt4",
        TrackInfo::original("It Has to Be This Way", "Jamie Christopherson"),
    ),
    (
        "kRN-DYgSOeQ",
        TrackInfo::original("Mob Kanjou no Bakuhatsu", "Mob Psycho 100 OST"),
    ),
    (
        "9C6TPDgpvJs",
        TrackInfo::original("Chronology, Pt. 2", "Jean-Michel Jarre"),
    ),
    (
        "-3rqQ2FshHE",
        TrackInfo::original("The Middleman", "Ecliptica OST"),
    ),
    (
        "XlILSmGtT64",
        TrackInfo::original("Event Horizon", "Heaven Pierce Her"),
    ),
    (
        "OP63BRzKmB0",
        TrackInfo::original("Blade Runner (End Titles)", "Vangelis"),
    ),
    (
        "xOeb7StJlRc",
        TrackInfo::original("Uncontrollable", "Xenoblade Chronicles X"),
    ),
    (
        "VKfyq_hOL0c",
        TrackInfo::original("Self-Embodiment of Perfection", "Alisa Okehazama"),
    ),
    (
        "_D0YiIzjzyg",
        TrackInfo::original("Transformation", "Yoshimasa Terui"),
    ),
    (
        "FkGcXc4XeIA",
        TrackInfo::added_boss("Steel Haze (Rusted Pride)", "Kota Hoshino"),
    ),
    (
        "RycVMzNnt0c",
        TrackInfo::added_boss("Bipolar Nightmare", "Keigo Hoashi"),
    ),
    (
        "BQ9KWyufjCU",
        TrackInfo::original("Dawnseeker Battle Theme", "Arknights"),
    ),
    ("BJU0E1KHjzk", TrackInfo::original("Cryptarithm", "Sakuzyo")),
    (
        "xxqnL7Or2m0",
        TrackInfo::original("The Malevolent Hero", "Robert Russell"),
    ),
    (
        "zsCD5XCu6CM",
        TrackInfo::original("Somewhere I Belong", "Linkin Park"),
    ),
    (
        "rgnSmH3lU84",
        TrackInfo::original("Voices", "Monster Siren Records"),
    ),
    (
        "egKdBc1Ukrw",
        TrackInfo::original("Intervallo VI-EX Boss 1", "Limbus Company OST"),
    ),
    (
        "E-xg-GO73-Q",
        TrackInfo::original("Ptolemy", "Rocket Scientists"),
    ),
    (
        "LwrbjsO1su0",
        TrackInfo::original("The Comrade's Song - One", "Drakengard 3 OST"),
    ),
    (
        "h-rj8HVW3PQ",
        TrackInfo::original("A Stranger I Remain", "Jamie Christopherson"),
    ),
    (
        "xRHVX2A8L5s",
        TrackInfo::added_boss("eScape", "Masayoshi Soken"),
    ),
];

pub(crate) fn track_info(id: &str) -> Option<TrackInfo> {
    STAGE_TITLES
        .iter()
        .chain(BOSS_TITLES.iter())
        .find(|(track_id, _)| *track_id == id)
        .map(|(_, info)| *info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_track_has_title_artist_and_origin() {
        let all_ids = super::super::tracks::all();
        assert_eq!(all_ids.len(), STAGE_TITLES.len() + BOSS_TITLES.len());
        let mut original_count = 0usize;
        let mut added_count = 0usize;
        for track_id in all_ids {
            let info = track_info(track_id).expect("every track has title metadata");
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
        use super::super::tracks::{REDONE_STAGE_TRACKS, StageId, StageTier};
        const EXTRA_FORBIDDEN_STAGE_ARTISTS: &[&str] = &["Toby Fox"];
        const NIER_ARTISTS: &[&str] = &["Keigo Hoashi", "Keiichi Okabe"];

        let boss_artists: std::collections::HashSet<&str> =
            BOSS_TITLES.iter().map(|(_, info)| info.artist).collect();

        for track in REDONE_STAGE_TRACKS {
            let info = track_info(track.id).expect("redone track metadata");
            let is_copied_city_nier = NIER_ARTISTS.contains(&info.artist);
            assert!(
                (!boss_artists.contains(info.artist) || is_copied_city_nier)
                    && !EXTRA_FORBIDDEN_STAGE_ARTISTS.contains(&info.artist),
                "redone stage track {} ({} - {}) collides with a boss composer",
                track.id,
                info.title,
                info.artist
            );
        }

        for stage_id in StageId::ALL {
            for tier in StageTier::ALL {
                for track in stage_id.tracks_for(tier) {
                    let info = track_info(track.id).expect("stage track metadata");
                    if info.origin == TrackOrigin::Original {
                        continue;
                    }
                    let is_copied_city_nier =
                        stage_id == StageId::CopiedCity && NIER_ARTISTS.contains(&info.artist);
                    assert!(
                        (!boss_artists.contains(info.artist) || is_copied_city_nier)
                            && !EXTRA_FORBIDDEN_STAGE_ARTISTS.contains(&info.artist),
                        "{stage_id:?} {tier:?} added track {} ({} - {}) collides with a boss composer",
                        track.id,
                        info.title,
                        info.artist
                    );
                    if NIER_ARTISTS.contains(&info.artist) {
                        assert_eq!(
                            stage_id,
                            StageId::CopiedCity,
                            "NieR track {} ({}) should stay exclusive to CopiedCity",
                            track.id,
                            info.title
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

        let added_boss = track_info("pvy9km7g6fw").expect("bury the light");
        assert_eq!(added_boss.origin, TrackOrigin::Added);
        assert_eq!(added_boss.origin_summary(), "Added boss theme");
    }
}
