use crate::game::names::boss_name;
use crate::game::run::base_name;

pub(crate) type VideoId = &'static str;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Track {
    pub id: VideoId,
    pub start_ms: u32,
    pub loop_start_ms: u32,
    pub loop_end_ms: u32,
    pub skip_start_ms: u32,
    pub skip_end_ms: u32,
    pub is_looping: bool,
}

impl Track {
    pub(crate) const fn from(id: VideoId) -> Track {
        Track {
            id,
            start_ms: 0,
            loop_start_ms: 0,
            loop_end_ms: 0,
            skip_start_ms: 0,
            skip_end_ms: 0,
            is_looping: true,
        }
    }

    pub(crate) const fn from_start(id: VideoId, start_ms: u32) -> Track {
        Track {
            id,
            start_ms,
            loop_start_ms: start_ms,
            loop_end_ms: 0,
            skip_start_ms: 0,
            skip_end_ms: 0,
            is_looping: true,
        }
    }

    pub(crate) const fn looped(
        id: VideoId,
        start_ms: u32,
        loop_start_ms: u32,
        loop_end_ms: u32,
    ) -> Track {
        Track {
            id,
            start_ms,
            loop_start_ms,
            loop_end_ms,
            skip_start_ms: 0,
            skip_end_ms: 0,
            is_looping: true,
        }
    }

    pub(crate) const fn with_skip(
        id: VideoId,
        start_ms: u32,
        loop_start_ms: u32,
        loop_end_ms: u32,
        skip_start_ms: u32,
        skip_end_ms: u32,
    ) -> Track {
        Track {
            id,
            start_ms,
            loop_start_ms,
            loop_end_ms,
            skip_start_ms,
            skip_end_ms,
            is_looping: true,
        }
    }

    pub(crate) const fn one_shot(id: VideoId, start_ms: u32, end_ms: u32) -> Track {
        Track {
            id,
            start_ms,
            loop_start_ms: start_ms,
            loop_end_ms: end_ms,
            skip_start_ms: 0,
            skip_end_ms: 0,
            is_looping: false,
        }
    }

    pub(crate) const fn has_skip(self) -> bool {
        self.skip_end_ms > self.skip_start_ms
    }
}

pub(crate) const LOBBY: Track = Track::looped("C6Ir95oKIzg", 22_610, 12_910, 314_920);

pub(crate) const INTERMISSION: &[Track] = &[
    Track::from("so2jp2gtVnk"),
    Track::from("M3S5hhvpDDg"),
    Track::from_start("0-jvmh_lMXI", 17_360),
    Track::from_start("fOzvP1I5tLU", 9_400),
];

pub(crate) const STAGE_EARLY: &[Track] = &[
    Track::from_start("dSpYUpBYhwA", 20),
    Track::looped("VOvAN-b2nJI", 4_230, 12_300, 201_390),
    Track::looped("v3a2d4LxeVY", 11_830, 0, 248_870),
    Track::looped("aNq4t6ECNW4", 7_870, 0, 214_200),
    Track::looped("Okh-AFhiMaY", 134_100, 131_920, 404_720),
];

pub(crate) const STAGE_MIDDLE: &[Track] = &[
    Track::from_start("s_n5FREXbhc", 3_390),
    Track::looped("lvPTvb5yKeo", 18_800, 16_520, 205_510),
    Track::looped("0OAPf23pw8g", 1_600, 180, 230_180),
    Track::from_start("zW3pe375HR0", 9_760),
    Track::from("wPbiCNlBVZ0"),
];

pub(crate) const STAGE_LATE: &[Track] = &[
    Track::from_start("n_Bcd9GL66s", 65_290),
    Track::from("ysPtBjY8o_A"),
    Track::from_start("DR9fDT0T_H8", 33_780),
    Track::from("IYk5sZJxFtM"),
    Track::looped("AiHXaMT9x7s", 384_430, 377_480, 520_360),
];

pub(crate) const BRINGER_DESERT: Track = Track::looped("yVXwqsJHHFA", 0, 108_015, 175_780);
pub(crate) const JIM_ENDING: Track = Track::one_shot("6lCwwTUl2d0", 406_590, 483_760);
pub(crate) const END_OF_TIME: Track = Track::looped("1Yl9jtK8fc4", 280, 160, 203_040);

const TRACKS: &[(&str, &[Track])] = &[
    (
        "Abaddon",
        &[
            Track::looped("wc1s_OhhMsc", 1_860, 1_480, 135_590),
            Track::looped("FOrPd81RicU", 1_860, 1_320, 136_080),
        ],
    ),
    ("Amaziah", &[Track::looped("Sqhi0qWnftk", 840, 840, 0)]),
    ("Beelzebub", &[Track::looped("UQVOQPBXiJM", 500, 500, 0)]),
    (
        "Bravera",
        &[
            Track::looped("5uA_RdV2_-E", 13_700, 13_700, 0),
            Track::looped("a2xDbnK65cc", 28_550, 540, 403_820),
        ],
    ),
    (
        "Buff Noob",
        &[Track::looped("0bOUOCo6NLQ", 15_130, 15_130, 0)],
    ),
    (
        "Cone Head",
        &[
            Track::with_skip("4d6WNmJo--E", 600, 16_440, 240_150, 12_100, 16_440),
            Track::looped("MeZ6ECW4tWk", 500, 500, 220_000),
        ],
    ),
    (
        "Corus",
        &[
            Track::looped("_ysPpT7-f4o", 6_920, 6_920, 234_590),
            Track::looped("_ysPpT7-f4o", 254_500, 234_590, 411_530),
        ],
    ),
    (
        "Darkmouth",
        &[Track::looped("XSwD3qXC0Do", 6_410, 6_410, 0)],
    ),
    (
        "Despair",
        &[
            Track::looped("oLhpO7cxEyI", 2_670, 2_670, 0),
            Track::looped("tSSSxEuwvE4", 920, 920, 0),
        ],
    ),
    (
        "Gilgamesh",
        &[
            Track::looped("L5q4uYj-gyg", 385, 385, 232_880),
            Track::looped("9E0xFvFCUTM", 0, 0, 418_390),
            Track::looped("opvuEVpl_PM", 125, 125, 283_600),
        ],
    ),
    (
        "Golden Grouch",
        &[Track::looped("eICijnr1k_I", 48_230, 39_930, 390_890)],
    ),
    ("Ha'Kli", &[Track::looped("8rEw9sCwo8E", 0, 0, 496_900)]),
    (
        "Irides",
        &[
            Track::looped("6EMGkxH2PcY", 1_220, 1_220, 0),
            Track::looped("qtqRVmMvgps", 400, 400, 0),
        ],
    ),
    (
        "Jacked O' Lantern",
        &[Track::looped("8nW-IPrzM1g", 27_420, 27_180, 250_230)],
    ),
    (
        "Jim C. Bringer",
        &[
            Track::looped("j4xCb_OU_lM", 315_000, 314_690, 680_410),
            Track::looped("gFaC-RJv_z8", 4_130, 4_130, 0),
            Track::with_skip("kxrsAVfW4Nw", 30_290, 30_170, 386_000, 271_140, 311_350),
        ],
    ),
    (
        "Kakarot",
        &[Track::looped("FTRsxfE1WIU", 21_490, 21_490, 0)],
    ),
    (
        "Khepri",
        &[
            Track::looped("WpY2nk_oN_c", 14_530, 14_530, 0),
            Track::looped("E-ioB0f0Ot0", 280, 280, 189_910),
        ],
    ),
    (
        "Kodama",
        &[Track::looped("Oj6m8sJfbdU", 105_820, 2_930, 248_440)],
    ),
    (
        "M-41-D",
        &[
            Track::looped("X6y7BR5EcpA", 460, 460, 195_580),
            Track::looped("GKje6sxXszQ", 0, 0, 182_440),
        ],
    ),
    ("Maxipuss", &[Track::looped("oKW7QUVavsE", 4_150, 4_150, 0)]),
    (
        "Melgor Johnson",
        &[
            Track::looped("KetDSVHQU7Y", 7_680, 7_680, 0),
            Track::looped("rOmD2CQGgt4", 3_200, 350, 163_800),
        ],
    ),
    (
        "Mephiel",
        &[
            Track::looped("kRN-DYgSOeQ", 8_140, 8_140, 0),
            Track::looped("9C6TPDgpvJs", 65_490, 65_490, 0),
        ],
    ),
    (
        "Middleman",
        &[Track::looped("-3rqQ2FshHE", 4_390, 60, 189_870)],
    ),
    (
        "NX-Obsidian",
        &[Track::looped("XlILSmGtT64", 10_620, 10_620, 0)],
    ),
    ("NaN", &[Track::looped("OP63BRzKmB0", 17_560, 17_560, 0)]),
    (
        "Neo Pilot",
        &[Track::looped("xOeb7StJlRc", 740, 780, 222_690)],
    ),
    (
        "O-One",
        &[
            Track::looped("VKfyq_hOL0c", 240, 31_050, 103_070),
            Track::looped("_D0YiIzjzyg", 38_030, 38_030, 0),
        ],
    ),
    (
        "Onyx Pilot",
        &[
            Track::looped("FkGcXc4XeIA", 750, 750, 212_660),
            Track::looped("T928kJvqTlo", 260, 260, 142_490),
        ],
    ),
    (
        "Pandora",
        &[
            Track::looped("BQ9KWyufjCU", 8_200, 8_200, 0),
            Track::looped("BJU0E1KHjzk", 103_010, 3_350, 148_040),
        ],
    ),
    ("Pride", &[Track::looped("xxqnL7Or2m0", 49_310, 49_310, 0)]),
    ("Steven", &[Track::looped("zsCD5XCu6CM", 23_670, 23_670, 0)]),
    (
        "The Black Lily",
        &[Track::looped("rgnSmH3lU84", 2_170, 1_060, 243_990)],
    ),
    (
        "The Gravetender",
        &[Track::looped("egKdBc1Ukrw", 300, 0, 157_800)],
    ),
    ("Vesra", &[Track::looped("E-xg-GO73-Q", 66_110, 66_110, 0)]),
    (
        "Yuki",
        &[
            Track::from("LwrbjsO1su0"),
            Track::looped("h-rj8HVW3PQ", 3_430, 3_150, 259_710),
        ],
    ),
    ("Zaveah", &[Track::looped("SYUHaf0BxFo", 270, 270, 128_580)]),
];

fn key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

fn canonical_boss_key(normalized: &str) -> &str {
    match normalized {
        "queenvolt" => "zaveah",
        _ => normalized,
    }
}

fn phases(base: &str) -> Option<&'static [Track]> {
    let wanted = key(&boss_name(base));
    let raw = key(base);
    let wanted = canonical_boss_key(&wanted);
    let raw = canonical_boss_key(&raw);
    TRACKS
        .iter()
        .find(|(name, _)| {
            let have = key(name);
            have == wanted || have == raw
        })
        .map(|(_, tracks)| *tracks)
}

pub(crate) fn track_for(boss: &str, phase: u32) -> Option<Track> {
    let tracks = phases(base_name(boss))?;
    let last = crate::numeric::to_usize(phase.max(1)).min(tracks.len());
    tracks.get(last.checked_sub(1)?).copied()
}

fn non_boss_tracks() -> impl Iterator<Item = Track> {
    [LOBBY, BRINGER_DESERT, JIM_ENDING, END_OF_TIME]
        .into_iter()
        .chain(INTERMISSION.iter().copied())
        .chain(STAGE_EARLY.iter().copied())
        .chain(STAGE_MIDDLE.iter().copied())
        .chain(STAGE_LATE.iter().copied())
}

pub(crate) fn named(selector: &str) -> Option<Track> {
    match selector.to_ascii_lowercase().as_str() {
        "lobby" => Some(LOBBY),
        "intermission" => Some(INTERMISSION[0]),
        "bringer" => Some(BRINGER_DESERT),
        "jim-ending" => Some(JIM_ENDING),
        "end-of-time" => Some(END_OF_TIME),
        _ => None,
    }
}

fn internal_boss_id(display_name: &str) -> &str {
    match display_name {
        "Abaddon" => "ManalyteAncient",
        "Cone Head" => "ConeHead",
        "Irides" => "Obisidus",
        "Jim C. Bringer" => "JimBringer",
        "Khepri" => "AntKing",
        "M-41-D" => "M41D",
        "Melgor Johnson" => "Melon",
        "O-One" => "Oone",
        "Onyx Pilot" => "OnyxPilot",
        _ => display_name,
    }
}

pub(crate) fn next_phase(track: Track) -> Option<Track> {
    if track == JIM_ENDING {
        return Some(END_OF_TIME);
    }
    if track_for("JimBringer", 3) == Some(track) {
        return Some(JIM_ENDING);
    }
    if track_for("Gilgamesh", 3) == Some(track) {
        return Some(END_OF_TIME);
    }
    TRACKS.iter().find_map(|(boss, phases)| {
        let at = phases.iter().position(|have| *have == track)?;
        let next = phases.get(at + 1).copied()?;
        let id = internal_boss_id(boss);
        let has_next = if at == 0 {
            crate::game::names::has_next_phase(id)
        } else {
            crate::game::names::has_next_phase(&format!("{id}Phase{}", at + 1))
        };
        has_next.then_some(next)
    })
}

pub(crate) fn track_by_id(id: &str) -> Option<Track> {
    TRACKS
        .iter()
        .flat_map(|(_, phases)| phases.iter().copied())
        .chain(non_boss_tracks())
        .find(|track| track.id == id)
}

pub(crate) fn all() -> Vec<VideoId> {
    let mut out: Vec<VideoId> = Vec::new();
    for id in TRACKS
        .iter()
        .flat_map(|(_, phases)| phases.iter().copied())
        .chain(non_boss_tracks())
        .map(|track| track.id)
    {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

pub(crate) fn prefetch_order() -> Vec<VideoId> {
    let mut out: Vec<VideoId> = Vec::new();
    for id in std::iter::once(LOBBY)
        .chain(STAGE_EARLY.iter().copied())
        .chain(INTERMISSION.iter().copied())
        .chain(STAGE_MIDDLE.iter().copied())
        .chain(STAGE_LATE.iter().copied())
        .chain(std::iter::once(BRINGER_DESERT))
        .chain(TRACKS.iter().flat_map(|(_, phases)| phases.iter().copied()))
        .chain([JIM_ENDING, END_OF_TIME])
        .map(|track| track.id)
    {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

fn all_ids() -> &'static [VideoId] {
    static ALL_TRACK_IDS: std::sync::OnceLock<Vec<VideoId>> = std::sync::OnceLock::new();
    ALL_TRACK_IDS.get_or_init(all)
}

pub(crate) fn index_of(id: &str) -> Option<usize> {
    all_ids().iter().position(|candidate| *candidate == id)
}

pub(crate) fn id_by_index(index: usize) -> Option<VideoId> {
    all_ids().get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::run::phase_number;
    use crate::music::fetch::is_youtube_id;

    fn boss_track(boss: &str) -> Option<Track> {
        track_for(boss, phase_number(boss))
    }

    fn boss_id(boss: &str) -> Option<VideoId> {
        boss_track(boss).map(|track| track.id)
    }

    const EXPECTED: &[(&str, u32, Track)] = &[
        (
            "ManalyteAncient",
            1,
            Track::looped("wc1s_OhhMsc", 1_860, 1_480, 135_590),
        ),
        (
            "ManalyteAncient",
            2,
            Track::looped("FOrPd81RicU", 1_860, 1_320, 136_080),
        ),
        ("Amaziah", 1, Track::looped("Sqhi0qWnftk", 840, 840, 0)),
        ("FlyLord", 1, Track::looped("UQVOQPBXiJM", 500, 500, 0)),
        (
            "Bravera",
            1,
            Track::looped("5uA_RdV2_-E", 13_700, 13_700, 0),
        ),
        (
            "Bravera",
            2,
            Track::looped("a2xDbnK65cc", 28_550, 540, 403_820),
        ),
        (
            "BuffNoob",
            1,
            Track::looped("0bOUOCo6NLQ", 15_130, 15_130, 0),
        ),
        (
            "ConeHead",
            1,
            Track::with_skip("4d6WNmJo--E", 600, 16_440, 240_150, 12_100, 16_440),
        ),
        (
            "ConeHead",
            2,
            Track::looped("MeZ6ECW4tWk", 500, 500, 220_000),
        ),
        (
            "Corus",
            1,
            Track::looped("_ysPpT7-f4o", 6_920, 6_920, 234_590),
        ),
        (
            "Corus",
            2,
            Track::looped("_ysPpT7-f4o", 254_500, 234_590, 411_530),
        ),
        (
            "DarkMouth",
            1,
            Track::looped("XSwD3qXC0Do", 6_410, 6_410, 0),
        ),
        ("Despair", 1, Track::looped("oLhpO7cxEyI", 2_670, 2_670, 0)),
        ("Despair", 2, Track::looped("tSSSxEuwvE4", 920, 920, 0)),
        (
            "Gilgamesh",
            1,
            Track::looped("L5q4uYj-gyg", 385, 385, 232_880),
        ),
        ("Gilgamesh", 2, Track::looped("9E0xFvFCUTM", 0, 0, 418_390)),
        (
            "Gilgamesh",
            3,
            Track::looped("opvuEVpl_PM", 125, 125, 283_600),
        ),
        (
            "GoldenGrouch",
            1,
            Track::looped("eICijnr1k_I", 48_230, 39_930, 390_890),
        ),
        ("Hakli", 1, Track::looped("8rEw9sCwo8E", 0, 0, 496_900)),
        ("Obisidus", 1, Track::looped("6EMGkxH2PcY", 1_220, 1_220, 0)),
        ("Obisidus", 2, Track::looped("qtqRVmMvgps", 400, 400, 0)),
        (
            "JackedPumpkin",
            1,
            Track::looped("8nW-IPrzM1g", 27_420, 27_180, 250_230),
        ),
        (
            "JimBringer",
            1,
            Track::looped("j4xCb_OU_lM", 315_000, 314_690, 680_410),
        ),
        (
            "JimBringer",
            2,
            Track::looped("gFaC-RJv_z8", 4_130, 4_130, 0),
        ),
        (
            "JimBringer",
            3,
            Track::with_skip("kxrsAVfW4Nw", 30_290, 30_170, 386_000, 271_140, 311_350),
        ),
        (
            "Kakarot",
            1,
            Track::looped("FTRsxfE1WIU", 21_490, 21_490, 0),
        ),
        (
            "AntKing",
            1,
            Track::looped("WpY2nk_oN_c", 14_530, 14_530, 0),
        ),
        (
            "AntKing",
            2,
            Track::looped("E-ioB0f0Ot0", 280, 280, 189_910),
        ),
        (
            "Kodama",
            1,
            Track::looped("Oj6m8sJfbdU", 105_820, 2_930, 248_440),
        ),
        ("M41D", 1, Track::looped("X6y7BR5EcpA", 460, 460, 195_580)),
        ("M41D", 2, Track::looped("GKje6sxXszQ", 0, 0, 182_440)),
        ("Maxipuss", 1, Track::looped("oKW7QUVavsE", 4_150, 4_150, 0)),
        ("Melon", 1, Track::looped("KetDSVHQU7Y", 7_680, 7_680, 0)),
        (
            "Melon",
            2,
            Track::looped("rOmD2CQGgt4", 3_200, 350, 163_800),
        ),
        ("Mephiel", 1, Track::looped("kRN-DYgSOeQ", 8_140, 8_140, 0)),
        (
            "Mephiel",
            2,
            Track::looped("9C6TPDgpvJs", 65_490, 65_490, 0),
        ),
        (
            "Middleman",
            1,
            Track::looped("-3rqQ2FshHE", 4_390, 60, 189_870),
        ),
        (
            "NXObsidian",
            1,
            Track::looped("XlILSmGtT64", 10_620, 10_620, 0),
        ),
        ("Nan", 1, Track::looped("OP63BRzKmB0", 17_560, 17_560, 0)),
        (
            "NeoPilot",
            1,
            Track::looped("xOeb7StJlRc", 740, 780, 222_690),
        ),
        (
            "Oone",
            1,
            Track::looped("VKfyq_hOL0c", 240, 31_050, 103_070),
        ),
        ("Oone", 2, Track::looped("_D0YiIzjzyg", 38_030, 38_030, 0)),
        (
            "OnyxPilot",
            1,
            Track::looped("FkGcXc4XeIA", 750, 750, 212_660),
        ),
        (
            "OnyxPilot",
            2,
            Track::looped("T928kJvqTlo", 260, 260, 142_490),
        ),
        ("Pandora", 1, Track::looped("BQ9KWyufjCU", 8_200, 8_200, 0)),
        (
            "Pandora",
            2,
            Track::looped("BJU0E1KHjzk", 103_010, 3_350, 148_040),
        ),
        ("Pride", 1, Track::looped("xxqnL7Or2m0", 49_310, 49_310, 0)),
        ("Steven", 1, Track::looped("zsCD5XCu6CM", 23_670, 23_670, 0)),
        (
            "BlackLily",
            1,
            Track::looped("rgnSmH3lU84", 2_170, 1_060, 243_990),
        ),
        (
            "Gravetender",
            1,
            Track::looped("egKdBc1Ukrw", 300, 0, 157_800),
        ),
        (
            "QueenBug",
            1,
            Track::looped("E-xg-GO73-Q", 66_110, 66_110, 0),
        ),
        ("Yuki", 1, Track::from("LwrbjsO1su0")),
        (
            "Yuki",
            2,
            Track::looped("h-rj8HVW3PQ", 3_430, 3_150, 259_710),
        ),
        ("Zaveah", 1, Track::looped("SYUHaf0BxFo", 270, 270, 128_580)),
        (
            "QueenVolt",
            1,
            Track::looped("SYUHaf0BxFo", 270, 270, 128_580),
        ),
    ];

    #[test]
    fn all_36_bosses_and_phases_resolve_to_expected_tracks() {
        assert_eq!(TRACKS.len(), 36);
        assert!(TRACKS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for &(boss, phase, expected) in EXPECTED {
            assert_eq!(
                track_for(boss, phase),
                Some(expected),
                "{boss} phase {phase}"
            );
        }
    }

    #[test]
    fn corus_phases_share_id_but_differ_and_warm_next_phase() {
        let phase_one = boss_track("Corus").expect("Corus P1");
        let phase_two = boss_track("CorusPhase2").expect("Corus P2");
        assert_eq!(phase_one.id, phase_two.id);
        assert_ne!(phase_one, phase_two);
        assert_eq!(next_phase(phase_one), Some(phase_two));
        assert_eq!(next_phase(phase_two), None);
    }

    #[test]
    fn jim_bringer_warms_across_all_three_phases() {
        let phase_one = boss_track("JimBringer").expect("Jim P1");
        let phase_two = boss_track("JimBringerPhase2").expect("Jim P2");
        let phase_three = boss_track("JimBringerPhase3").expect("Jim P3");
        assert_eq!(next_phase(phase_one), Some(phase_two));
        assert_eq!(next_phase(phase_two), Some(phase_three));
        assert_eq!(next_phase(phase_three), Some(JIM_ENDING));
        assert_eq!(next_phase(JIM_ENDING), Some(END_OF_TIME));
        assert_eq!(next_phase(END_OF_TIME), None);
        assert_eq!(next_phase(Track::from("Sqhi0qWnftk")), None);
        assert_eq!(next_phase(Track::from("not-a-track")), None);
    }

    #[test]
    fn gilgamesh_and_multi_phase_warming_respect_has_next_phase() {
        let gilgamesh_one = boss_track("Gilgamesh").expect("Gilgamesh P1");
        let gilgamesh_two = boss_track("GilgameshPhase2").expect("Gilgamesh P2");
        let gilgamesh_three = boss_track("GilgameshPhase3").expect("Gilgamesh P3");
        assert_eq!(next_phase(gilgamesh_one), Some(gilgamesh_two));
        assert_eq!(next_phase(gilgamesh_two), Some(gilgamesh_three));
        assert_eq!(next_phase(gilgamesh_three), Some(END_OF_TIME));

        for boss in ["M41D", "Oone", "Pandora"] {
            let phase_one = boss_track(boss).expect("boss P1");
            assert_eq!(
                next_phase(phase_one),
                None,
                "{boss} should not warm unused Phase 2"
            );
        }

        for boss in [
            "Yuki",
            "ManalyteAncient",
            "AntKing",
            "ConeHead",
            "Bravera",
            "Mephiel",
        ] {
            let phase_one = boss_track(boss).expect("boss P1");
            let phase_two = track_for(boss, 2).expect("boss P2");
            assert_eq!(next_phase(phase_one), Some(phase_two), "{boss}");
        }

        let onyx_one = boss_track("OnyxPilot").expect("Onyx Pilot P1");
        let onyx_two = boss_track("OnyxPilotPhase2").expect("Onyx Pilot P2");
        assert_eq!(
            next_phase(onyx_one),
            crate::game::names::has_next_phase("OnyxPilot").then_some(onyx_two)
        );
        assert_eq!(next_phase(onyx_two), None);
    }

    #[test]
    fn a_missing_phase_falls_back_to_the_last_known_track() {
        assert_eq!(boss_id("ConeHeadPhase3"), Some("MeZ6ECW4tWk"));
        assert_eq!(boss_id("AntKingPhase3"), Some("E-ioB0f0Ot0"));
        assert_eq!(boss_id("JimBringerPhase4"), Some("kxrsAVfW4Nw"));
        assert_eq!(track_for("Corus", 0), track_for("Corus", 1));
    }

    #[test]
    fn unknown_bosses_stay_silent() {
        assert_eq!(boss_track("SomeNewBoss"), None);
    }

    #[test]
    fn every_id_is_a_youtube_id_and_safe_as_a_file_name() {
        let track_ids = all();
        assert_eq!(track_ids.len(), 76);
        assert!(track_ids.iter().all(|id| is_youtube_id(id)));
        let mut folded: Vec<String> = track_ids.iter().map(|id| id.to_ascii_lowercase()).collect();
        folded.sort();
        folded.dedup();
        assert_eq!(folded.len(), track_ids.len());

        let ordered = prefetch_order();
        assert_eq!(ordered.len(), track_ids.len());
        assert_eq!(ordered[0], LOBBY.id);
        assert_eq!(ordered[1], STAGE_EARLY[0].id);
        assert_eq!(ordered[1 + STAGE_EARLY.len()], INTERMISSION[0].id);
        let mut sorted_ordered = ordered;
        sorted_ordered.sort_unstable();
        let mut sorted_all = track_ids;
        sorted_all.sort_unstable();
        assert_eq!(sorted_ordered, sorted_all);
    }

    #[test]
    fn non_boss_selectors_and_ids_resolve() {
        assert_eq!(named("lobby"), Some(LOBBY));
        assert_eq!(named("LOBBY"), Some(LOBBY));
        assert_eq!(named("Intermission"), Some(INTERMISSION[0]));
        assert_eq!(named("bringer"), Some(BRINGER_DESERT));
        assert_eq!(named("Jim-Ending"), Some(JIM_ENDING));
        assert_eq!(named("END-OF-TIME"), Some(END_OF_TIME));
        assert_eq!(named("unknown"), None);
        const {
            assert!(!JIM_ENDING.is_looping);
        }
        for track in non_boss_tracks() {
            assert_eq!(track_by_id(track.id), Some(track));
        }
    }

    #[test]
    fn all_catalog_tracks_satisfy_range_and_skip_invariants() {
        for &(boss, phases) in TRACKS {
            assert!(!phases.is_empty(), "{boss} has no tracks");
            for (phase_index, track) in phases.iter().enumerate() {
                assert!(
                    track.is_looping,
                    "{boss} phase {} should loop",
                    phase_index + 1
                );
                assert_track_invariants(*track, &format!("{boss} phase {}", phase_index + 1));
            }
        }
        for track in non_boss_tracks() {
            assert_track_invariants(track, track.id);
        }
    }

    fn assert_track_invariants(track: Track, label: &str) {
        assert!(is_youtube_id(track.id), "{label} invalid id");
        assert!(
            track.loop_end_ms == 0
                || (track.loop_end_ms > track.start_ms && track.loop_end_ms > track.loop_start_ms),
            "{label} invalid loop range: {track:?}"
        );
        if track.has_skip() {
            assert!(
                track.skip_end_ms > track.skip_start_ms,
                "{label} invalid skip order: {track:?}"
            );
            assert!(
                track.skip_start_ms >= track.start_ms,
                "{label} skip starts before start_ms: {track:?}"
            );
            assert!(
                track.loop_end_ms == 0 || track.skip_end_ms <= track.loop_end_ms,
                "{label} skip ends after loop_end_ms: {track:?}"
            );
        }
    }
}
