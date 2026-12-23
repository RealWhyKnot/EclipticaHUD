mod stages;

use super::pcm::{MICRO_ALIGN_PAD_MS, SEAMLESS_LOOP_MS};
use crate::game::names::boss_name;
use crate::game::run::base_name;

pub(crate) type VideoId = &'static str;

const TRIM_MARGIN_MS: u32 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CacheWindow {
    pub start_ms: u32,
    pub end_ms: u32,
}

impl CacheWindow {
    pub(crate) const FULL: CacheWindow = CacheWindow {
        start_ms: 0,
        end_ms: 0,
    };

    pub(crate) const fn covers(self, needed: CacheWindow) -> bool {
        self.start_ms <= needed.start_ms
            && (self.end_ms == 0 || (needed.end_ms > 0 && needed.end_ms <= self.end_ms))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Track {
    pub id: VideoId,
    pub start_ms: u32,
    pub loop_start_ms: u32,
    pub loop_end_ms: u32,
    pub skip_start_ms: u32,
    pub skip_end_ms: u32,
    pub lead_in_ms: u32,
    pub fade_in_ms: u32,
    pub loop_fade_ms: u32,
    pub is_looping: bool,
}

impl Track {
    #[cfg(test)]
    pub(crate) const fn from(id: VideoId) -> Track {
        Track {
            id,
            start_ms: 0,
            loop_start_ms: 0,
            loop_end_ms: 0,
            skip_start_ms: 0,
            skip_end_ms: 0,
            lead_in_ms: 0,
            fade_in_ms: 0,
            loop_fade_ms: 0,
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
            lead_in_ms: 0,
            fade_in_ms: 0,
            loop_fade_ms: 0,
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
            lead_in_ms: 0,
            fade_in_ms: 0,
            loop_fade_ms: 0,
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
            lead_in_ms: 0,
            fade_in_ms: 0,
            loop_fade_ms: 0,
            is_looping: false,
        }
    }

    pub(crate) const fn with_entry(mut self, lead_in_ms: u32, fade_in_ms: u32) -> Track {
        self.lead_in_ms = lead_in_ms;
        self.fade_in_ms = fade_in_ms;
        self
    }

    #[cfg(test)]
    pub(crate) const fn with_loop_fade(mut self, loop_fade_ms: u32) -> Track {
        self.loop_fade_ms = loop_fade_ms;
        self
    }

    pub(crate) const fn effective_fade_in_ms(self, default_ms: u32) -> u32 {
        if self.fade_in_ms > 0 {
            self.fade_in_ms
        } else {
            default_ms
        }
    }

    pub(crate) const fn has_skip(self) -> bool {
        self.skip_end_ms > self.skip_start_ms
    }

    pub(crate) const fn needed_window(self) -> CacheWindow {
        let is_wrapped = self.is_looping && self.loop_start_ms < self.start_ms;
        let min_start = if is_wrapped {
            self.loop_start_ms
        } else {
            self.start_ms
        };
        let needs_pre_loop = self.is_looping
            && self.loop_fade_ms == 0
            && self.loop_start_ms <= self.start_ms.saturating_add(SEAMLESS_LOOP_MS);
        let pre_margin = if is_wrapped {
            SEAMLESS_LOOP_MS + MICRO_ALIGN_PAD_MS
        } else {
            SEAMLESS_LOOP_MS
        };
        let start_ms = if needs_pre_loop {
            min_start.saturating_sub(pre_margin)
        } else {
            min_start
        };
        CacheWindow {
            start_ms,
            end_ms: self.loop_end_ms,
        }
    }
}

use stages::non_boss_tracks;
pub(crate) use stages::{
    BRINGER_DESERT, END_OF_TIME, GILGAMESH_CLIMAX, INTERMISSION, JIM_ENDING, LOBBY,
    REDONE_STAGE_TRACKS, STAGE_EARLY, STAGE_LATE, STAGE_MIDDLE, StageId, StageTier,
};

const TRACKS: &[(&str, &[Track])] = &[
    (
        "Abaddon",
        &[
            Track::looped("wc1s_OhhMsc", 1_200, 27_501, 103_364).with_entry(4_000, 1_000),
            Track::looped("FOrPd81RicU", 1_860, 22_581, 105_773).with_entry(6_440, 1_000),
        ],
    ),
    (
        "Amaziah",
        &[Track::looped("Sqhi0qWnftk", 840, 35_373, 163_690).with_entry(4_160, 1_000)],
    ),
    (
        "Beelzebub",
        &[Track::looped("UQVOQPBXiJM", 500, 55_838, 140_738).with_entry(3_000, 2_000)],
    ),
    (
        "Bravera",
        &[
            Track::looped("5uA_RdV2_-E", 13_700, 278_357, 323_358).with_entry(4_200, 1_000),
            Track::looped("a2xDbnK65cc", 24_550, 38_229, 165_289).with_entry(4_550, 1_000),
        ],
    ),
    (
        "Buff Noob",
        &[Track::looped("0bOUOCo6NLQ", 11_130, 20_632, 76_632).with_entry(4_470, 1_000)],
    ),
    (
        "Cone Head",
        &[
            Track::with_skip("4d6WNmJo--E", 1_160, 91_073, 195_800, 12_100, 16_440)
                .with_entry(11_140, 1_000),
            Track::looped("MeZ6ECW4tWk", 540, 70_902, 201_607).with_entry(3_160, 1_000),
        ],
    ),
    (
        "Corus",
        &[
            Track::looped("_ysPpT7-f4o", 6_920, 9_921, 144_841).with_entry(3_200, 2_200),
            Track::looped("_ysPpT7-f4o", 254_500, 313_417, 388_004).with_entry(3_200, 2_200),
        ],
    ),
    (
        "Darkmouth",
        &[Track::looped("XSwD3qXC0Do", 5_200, 23_926, 91_344).with_entry(3_200, 1_000)],
    ),
    (
        "Despair",
        &[
            Track::looped("oLhpO7cxEyI", 2_670, 29_854, 149_890).with_entry(3_400, 1_600),
            Track::looped("tSSSxEuwvE4", 1_000, 92_659, 292_097).with_entry(2_800, 1_000),
        ],
    ),
    (
        "Doctor Beefcake",
        &[Track::looped("eCf5RFjRy7M", 6_100, 60_812, 165_812).with_entry(5_500, 1_000)],
    ),
    (
        "ERNA Slicer",
        &[Track::looped("pvy9km7g6fw", 21_600, 40_924, 556_124).with_entry(4_300, 1_000)],
    ),
    (
        "Gilgamesh",
        &[
            Track::looped("L5q4uYj-gyg", 5_500, 76_048, 182_478).with_entry(16_400, 1_200),
            Track::looped("9E0xFvFCUTM", 2_000, 120_474, 289_889).with_entry(45_400, 1_500),
            Track::looped("opvuEVpl_PM", 18_000, 58_756, 173_956).with_entry(5_200, 1_000),
        ],
    ),
    (
        "Golden Grouch",
        &[Track::looped("eICijnr1k_I", 42_230, 140_478, 326_478).with_entry(6_200, 1_000)],
    ),
    (
        "Ha'Kli",
        &[Track::looped("8rEw9sCwo8E", 9_000, 17_202, 495_282).with_entry(6_000, 1_000)],
    ),
    (
        "Irides",
        &[
            Track::looped("6EMGkxH2PcY", 1_220, 94_825, 243_425).with_entry(3_400, 2_000),
            Track::looped("qtqRVmMvgps", 400, 3_187, 102_748).with_entry(3_200, 2_200),
        ],
    ),
    (
        "Jacked O' Lantern",
        &[Track::looped("8nW-IPrzM1g", 24_000, 79_966, 207_024).with_entry(5_300, 1_000)],
    ),
    (
        "Jim C. Bringer",
        &[
            Track::looped("j4xCb_OU_lM", 311_000, 472_059, 568_599).with_entry(4_200, 1_000),
            Track::looped("gFaC-RJv_z8", 0, 31_254, 212_415).with_entry(4_400, 1_000),
            Track::looped("kxrsAVfW4Nw", 26_000, 158_197, 246_197).with_entry(5_200, 1_000),
        ],
    ),
    (
        "Kakarot",
        &[Track::looped("FTRsxfE1WIU", 19_600, 65_207, 195_090).with_entry(3_300, 1_000)],
    ),
    (
        "Khepri",
        &[
            Track::looped("WpY2nk_oN_c", 14_530, 55_647, 184_308).with_entry(11_970, 1_000),
            Track::looped("E-ioB0f0Ot0", 790, 99_422, 137_824).with_entry(3_200, 2_200),
        ],
    ),
    (
        "Kodama",
        &[Track::looped("Oj6m8sJfbdU", 105_820, 3_121, 241_920).with_entry(6_400, 1_400)],
    ),
    (
        "M-41-D",
        &[
            Track::looped("X6y7BR5EcpA", 460, 60_352, 117_079).with_entry(4_140, 1_000),
            Track::looped("GKje6sxXszQ", 40, 17_324, 169_110).with_entry(3_500, 1_000),
        ],
    ),
    (
        "Maxipuss",
        &[Track::looped("oKW7QUVavsE", 240, 24_734, 102_570).with_entry(4_200, 1_000)],
    ),
    (
        "Melgor Johnson",
        &[
            Track::looped("KetDSVHQU7Y", 5_200, 67_490, 115_515).with_entry(4_600, 1_000),
            Track::looped("rOmD2CQGgt4", 280, 48_931, 161_321).with_entry(3_200, 1_400),
        ],
    ),
    (
        "Mephiel",
        &[
            Track::looped("kRN-DYgSOeQ", 4_000, 24_346, 70_702).with_entry(11_400, 1_000),
            Track::looped("9C6TPDgpvJs", 61_490, 108_147, 319_089).with_entry(4_200, 1_000),
        ],
    ),
    (
        "Middleman",
        &[Track::looped("-3rqQ2FshHE", 4_390, 43_234, 165_689).with_entry(12_700, 1_200)],
    ),
    (
        "NX-Obsidian",
        &[Track::looped("XlILSmGtT64", 8_600, 114_047, 266_714).with_entry(4_600, 1_000)],
    ),
    (
        "NaN",
        &[Track::looped("OP63BRzKmB0", 17_560, 25_182, 131_303).with_entry(6_200, 1_500)],
    ),
    (
        "Neo Pilot",
        &[Track::looped("xOeb7StJlRc", 740, 13_567, 196_995).with_entry(3_200, 2_000)],
    ),
    (
        "O-One",
        &[
            Track::looped("VKfyq_hOL0c", 440, 27_234, 81_234).with_entry(12_160, 1_200),
            Track::looped("_D0YiIzjzyg", 38_030, 42_421, 129_317).with_entry(13_200, 1_400),
        ],
    ),
    (
        "Onyx Pilot",
        &[
            Track::looped("FkGcXc4XeIA", 19_000, 73_665, 199_254).with_entry(13_700, 1_200),
            Track::looped("RycVMzNnt0c", 2_800, 146_253, 282_962).with_entry(2_300, 600),
        ],
    ),
    (
        "Pandora",
        &[
            Track::looped("BQ9KWyufjCU", 8_200, 100_760, 295_255).with_entry(4_500, 1_200),
            Track::looped("BJU0E1KHjzk", 103_010, 74_381, 129_911).with_entry(3_200, 1_800),
        ],
    ),
    (
        "Pride",
        &[Track::looped("xxqnL7Or2m0", 45_600, 103_191, 197_340).with_entry(4_200, 1_000)],
    ),
    (
        "Steven",
        &[Track::looped("zsCD5XCu6CM", 20_800, 83_457, 172_325).with_entry(4_300, 1_000)],
    ),
    (
        "The Black Lily",
        &[Track::looped("rgnSmH3lU84", 2_680, 96_393, 139_098).with_entry(7_420, 1_000)],
    ),
    (
        "The Gravetender",
        &[Track::looped("egKdBc1Ukrw", 300, 33_833, 132_816).with_entry(3_400, 2_000)],
    ),
    (
        "Vesra",
        &[Track::looped("E-xg-GO73-Q", 61_500, 122_803, 289_739).with_entry(4_900, 1_000)],
    ),
    (
        "Yuki",
        &[
            Track::looped("LwrbjsO1su0", 610, 15_501, 120_706).with_entry(3_600, 1_400),
            Track::looped("h-rj8HVW3PQ", 1_200, 28_582, 150_765).with_entry(4_200, 1_000),
        ],
    ),
    (
        "Zaveah",
        &[Track::looped("xRHVX2A8L5s", 1_780, 40_679, 149_920).with_entry(3_200, 2_200)],
    ),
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

pub(crate) fn track_for_boss(base: &str, phase: u32, subphase: u8) -> Option<Track> {
    let cleaned = base_name(base);
    if cleaned == "Gilgamesh" && phase >= 3 && subphase >= 1 {
        return Some(GILGAMESH_CLIMAX);
    }
    if matches!(cleaned, "Oone" | "M41D" | "Pandora" | "OnyxPilot") && phase == 1 && subphase >= 1 {
        return track_for(cleaned, 2);
    }
    track_for(cleaned, phase)
}

fn boss_tracks() -> impl Iterator<Item = Track> {
    TRACKS
        .iter()
        .flat_map(|(_, phases)| phases.iter().copied())
        .chain(std::iter::once(GILGAMESH_CLIMAX))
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
        return Some(GILGAMESH_CLIMAX);
    }
    if track == GILGAMESH_CLIMAX {
        return Some(END_OF_TIME);
    }
    TRACKS.iter().find_map(|(boss, phases)| {
        let at = phases.iter().position(|have| *have == track)?;
        let next = phases.get(at + 1).copied()?;
        let id = internal_boss_id(boss);
        let has_next = if at == 0 {
            crate::game::names::has_next_phase(id) || crate::game::names::has_subphase_track(id)
        } else {
            let phase_id = format!("{id}Phase{}", at + 1);
            crate::game::names::has_next_phase(&phase_id)
                || crate::game::names::has_subphase_track(&phase_id)
        };
        has_next.then_some(next)
    })
}

pub(crate) fn track_by_id(id: &str) -> Option<Track> {
    boss_tracks()
        .chain(non_boss_tracks())
        .find(|track| track.id == id)
}

pub(crate) fn cache_window(id: &str) -> CacheWindow {
    let mut min_start: Option<u32> = None;
    let mut max_end: Option<u32> = None;
    let mut needs_eof = false;
    for track in boss_tracks()
        .chain(non_boss_tracks())
        .filter(|track| track.id == id)
    {
        let needed = track.needed_window();
        min_start = Some(min_start.map_or(needed.start_ms, |have| have.min(needed.start_ms)));
        if needed.end_ms == 0 {
            needs_eof = true;
        } else {
            max_end = Some(max_end.map_or(needed.end_ms, |have| have.max(needed.end_ms)));
        }
    }
    let Some(start) = min_start else {
        return CacheWindow::FULL;
    };
    CacheWindow {
        start_ms: start.saturating_sub(TRIM_MARGIN_MS),
        end_ms: if needs_eof {
            0
        } else {
            max_end.map_or(0, |end| end.saturating_add(TRIM_MARGIN_MS))
        },
    }
}

pub(crate) fn all() -> Vec<VideoId> {
    let mut out: Vec<VideoId> = Vec::new();
    for id in boss_tracks().chain(non_boss_tracks()).map(|track| track.id) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

#[cfg(test)]
pub(crate) fn prefetch_order() -> Vec<VideoId> {
    prefetch_order_for(true)
}

pub(crate) fn prefetch_order_for(include_redone_stage: bool) -> Vec<VideoId> {
    let mut out: Vec<VideoId> = Vec::new();
    let opener: &[Track] = if include_redone_stage {
        StageId::HallOfBeginnings.tracks_for(StageTier::Early)
    } else {
        &[]
    };
    let redone: &[Track] = if include_redone_stage {
        REDONE_STAGE_TRACKS
    } else {
        &[]
    };
    for id in std::iter::once(LOBBY)
        .chain(opener.iter().copied())
        .chain(STAGE_EARLY.iter().copied())
        .chain(INTERMISSION.iter().copied())
        .chain(redone.iter().copied())
        .chain(STAGE_MIDDLE.iter().copied())
        .chain(STAGE_LATE.iter().copied())
        .chain(std::iter::once(BRINGER_DESERT))
        .chain(boss_tracks())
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
            Track::looped("wc1s_OhhMsc", 1_200, 27_501, 103_364).with_entry(4_000, 1_000),
        ),
        (
            "ManalyteAncient",
            2,
            Track::looped("FOrPd81RicU", 1_860, 22_581, 105_773).with_entry(6_440, 1_000),
        ),
        (
            "Amaziah",
            1,
            Track::looped("Sqhi0qWnftk", 840, 35_373, 163_690).with_entry(4_160, 1_000),
        ),
        (
            "FlyLord",
            1,
            Track::looped("UQVOQPBXiJM", 500, 55_838, 140_738).with_entry(3_000, 2_000),
        ),
        (
            "Bravera",
            1,
            Track::looped("5uA_RdV2_-E", 13_700, 278_357, 323_358).with_entry(4_200, 1_000),
        ),
        (
            "Bravera",
            2,
            Track::looped("a2xDbnK65cc", 24_550, 38_229, 165_289).with_entry(4_550, 1_000),
        ),
        (
            "BuffNoob",
            1,
            Track::looped("0bOUOCo6NLQ", 11_130, 20_632, 76_632).with_entry(4_470, 1_000),
        ),
        (
            "ConeHead",
            1,
            Track::with_skip("4d6WNmJo--E", 1_160, 91_073, 195_800, 12_100, 16_440)
                .with_entry(11_140, 1_000),
        ),
        (
            "ConeHead",
            2,
            Track::looped("MeZ6ECW4tWk", 540, 70_902, 201_607).with_entry(3_160, 1_000),
        ),
        (
            "Corus",
            1,
            Track::looped("_ysPpT7-f4o", 6_920, 9_921, 144_841).with_entry(3_200, 2_200),
        ),
        (
            "Corus",
            2,
            Track::looped("_ysPpT7-f4o", 254_500, 313_417, 388_004).with_entry(3_200, 2_200),
        ),
        (
            "DarkMouth",
            1,
            Track::looped("XSwD3qXC0Do", 5_200, 23_926, 91_344).with_entry(3_200, 1_000),
        ),
        (
            "Despair",
            1,
            Track::looped("oLhpO7cxEyI", 2_670, 29_854, 149_890).with_entry(3_400, 1_600),
        ),
        (
            "Despair",
            2,
            Track::looped("tSSSxEuwvE4", 1_000, 92_659, 292_097).with_entry(2_800, 1_000),
        ),
        (
            "DoctorBeefcake",
            1,
            Track::looped("eCf5RFjRy7M", 6_100, 60_812, 165_812).with_entry(5_500, 1_000),
        ),
        (
            "ERNASlicer",
            1,
            Track::looped("pvy9km7g6fw", 21_600, 40_924, 556_124).with_entry(4_300, 1_000),
        ),
        (
            "Gilgamesh",
            1,
            Track::looped("L5q4uYj-gyg", 5_500, 76_048, 182_478).with_entry(16_400, 1_200),
        ),
        (
            "Gilgamesh",
            2,
            Track::looped("9E0xFvFCUTM", 2_000, 120_474, 289_889).with_entry(45_400, 1_500),
        ),
        (
            "Gilgamesh",
            3,
            Track::looped("opvuEVpl_PM", 18_000, 58_756, 173_956).with_entry(5_200, 1_000),
        ),
        (
            "GoldenGrouch",
            1,
            Track::looped("eICijnr1k_I", 42_230, 140_478, 326_478).with_entry(6_200, 1_000),
        ),
        (
            "Hakli",
            1,
            Track::looped("8rEw9sCwo8E", 9_000, 17_202, 495_282).with_entry(6_000, 1_000),
        ),
        (
            "Obisidus",
            1,
            Track::looped("6EMGkxH2PcY", 1_220, 94_825, 243_425).with_entry(3_400, 2_000),
        ),
        (
            "Obisidus",
            2,
            Track::looped("qtqRVmMvgps", 400, 3_187, 102_748).with_entry(3_200, 2_200),
        ),
        (
            "JackedPumpkin",
            1,
            Track::looped("8nW-IPrzM1g", 24_000, 79_966, 207_024).with_entry(5_300, 1_000),
        ),
        (
            "JimBringer",
            1,
            Track::looped("j4xCb_OU_lM", 311_000, 472_059, 568_599).with_entry(4_200, 1_000),
        ),
        (
            "JimBringer",
            2,
            Track::looped("gFaC-RJv_z8", 0, 31_254, 212_415).with_entry(4_400, 1_000),
        ),
        (
            "JimBringer",
            3,
            Track::looped("kxrsAVfW4Nw", 26_000, 158_197, 246_197).with_entry(5_200, 1_000),
        ),
        (
            "Kakarot",
            1,
            Track::looped("FTRsxfE1WIU", 19_600, 65_207, 195_090).with_entry(3_300, 1_000),
        ),
        (
            "AntKing",
            1,
            Track::looped("WpY2nk_oN_c", 14_530, 55_647, 184_308).with_entry(11_970, 1_000),
        ),
        (
            "AntKing",
            2,
            Track::looped("E-ioB0f0Ot0", 790, 99_422, 137_824).with_entry(3_200, 2_200),
        ),
        (
            "Kodama",
            1,
            Track::looped("Oj6m8sJfbdU", 105_820, 3_121, 241_920).with_entry(6_400, 1_400),
        ),
        (
            "M41D",
            1,
            Track::looped("X6y7BR5EcpA", 460, 60_352, 117_079).with_entry(4_140, 1_000),
        ),
        (
            "M41D",
            2,
            Track::looped("GKje6sxXszQ", 40, 17_324, 169_110).with_entry(3_500, 1_000),
        ),
        (
            "Maxipuss",
            1,
            Track::looped("oKW7QUVavsE", 240, 24_734, 102_570).with_entry(4_200, 1_000),
        ),
        (
            "Melon",
            1,
            Track::looped("KetDSVHQU7Y", 5_200, 67_490, 115_515).with_entry(4_600, 1_000),
        ),
        (
            "Melon",
            2,
            Track::looped("rOmD2CQGgt4", 280, 48_931, 161_321).with_entry(3_200, 1_400),
        ),
        (
            "Mephiel",
            1,
            Track::looped("kRN-DYgSOeQ", 4_000, 24_346, 70_702).with_entry(11_400, 1_000),
        ),
        (
            "Mephiel",
            2,
            Track::looped("9C6TPDgpvJs", 61_490, 108_147, 319_089).with_entry(4_200, 1_000),
        ),
        (
            "Middleman",
            1,
            Track::looped("-3rqQ2FshHE", 4_390, 43_234, 165_689).with_entry(12_700, 1_200),
        ),
        (
            "NXObsidian",
            1,
            Track::looped("XlILSmGtT64", 8_600, 114_047, 266_714).with_entry(4_600, 1_000),
        ),
        (
            "Nan",
            1,
            Track::looped("OP63BRzKmB0", 17_560, 25_182, 131_303).with_entry(6_200, 1_500),
        ),
        (
            "NeoPilot",
            1,
            Track::looped("xOeb7StJlRc", 740, 13_567, 196_995).with_entry(3_200, 2_000),
        ),
        (
            "Oone",
            1,
            Track::looped("VKfyq_hOL0c", 440, 27_234, 81_234).with_entry(12_160, 1_200),
        ),
        (
            "Oone",
            2,
            Track::looped("_D0YiIzjzyg", 38_030, 42_421, 129_317).with_entry(13_200, 1_400),
        ),
        (
            "OnyxPilot",
            1,
            Track::looped("FkGcXc4XeIA", 19_000, 73_665, 199_254).with_entry(13_700, 1_200),
        ),
        (
            "OnyxPilot",
            2,
            Track::looped("RycVMzNnt0c", 2_800, 146_253, 282_962).with_entry(2_300, 600),
        ),
        (
            "Pandora",
            1,
            Track::looped("BQ9KWyufjCU", 8_200, 100_760, 295_255).with_entry(4_500, 1_200),
        ),
        (
            "Pandora",
            2,
            Track::looped("BJU0E1KHjzk", 103_010, 74_381, 129_911).with_entry(3_200, 1_800),
        ),
        (
            "Pride",
            1,
            Track::looped("xxqnL7Or2m0", 45_600, 103_191, 197_340).with_entry(4_200, 1_000),
        ),
        (
            "Steven",
            1,
            Track::looped("zsCD5XCu6CM", 20_800, 83_457, 172_325).with_entry(4_300, 1_000),
        ),
        (
            "BlackLily",
            1,
            Track::looped("rgnSmH3lU84", 2_680, 96_393, 139_098).with_entry(7_420, 1_000),
        ),
        (
            "Gravetender",
            1,
            Track::looped("egKdBc1Ukrw", 300, 33_833, 132_816).with_entry(3_400, 2_000),
        ),
        (
            "QueenBug",
            1,
            Track::looped("E-xg-GO73-Q", 61_500, 122_803, 289_739).with_entry(4_900, 1_000),
        ),
        (
            "Yuki",
            1,
            Track::looped("LwrbjsO1su0", 610, 15_501, 120_706).with_entry(3_600, 1_400),
        ),
        (
            "Yuki",
            2,
            Track::looped("h-rj8HVW3PQ", 1_200, 28_582, 150_765).with_entry(4_200, 1_000),
        ),
        (
            "Zaveah",
            1,
            Track::looped("xRHVX2A8L5s", 1_780, 40_679, 149_920).with_entry(3_200, 2_200),
        ),
        (
            "QueenVolt",
            1,
            Track::looped("xRHVX2A8L5s", 1_780, 40_679, 149_920).with_entry(3_200, 2_200),
        ),
    ];

    #[test]
    fn all_38_bosses_and_phases_resolve_to_expected_tracks() {
        assert_eq!(TRACKS.len(), 38);
        assert!(TRACKS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for &(boss, phase, expected) in EXPECTED {
            assert_eq!(
                track_for(boss, phase),
                Some(expected),
                "{boss} phase {phase}"
            );
        }
        assert_eq!(
            boss_track("DoctorBeefcake(Clone)"),
            track_for("Doctor Beefcake", 1)
        );
        assert_eq!(boss_track("ERNASlicer(Clone)"), track_for("ERNA Slicer", 1));
    }

    #[test]
    fn subphase_and_entry_fade_helpers_resolve_expected_tracks() {
        assert_eq!(track_for_boss("Gilgamesh", 3, 0), track_for("Gilgamesh", 3));
        assert_eq!(track_for_boss("Gilgamesh", 3, 1), Some(GILGAMESH_CLIMAX));
        assert_eq!(track_for_boss("Gilgamesh", 4, 2), Some(GILGAMESH_CLIMAX));
        assert_eq!(track_for_boss("Gilgamesh", 2, 1), track_for("Gilgamesh", 2));

        for boss in ["Oone", "M41D", "Pandora", "OnyxPilot"] {
            assert_eq!(track_for_boss(boss, 1, 0), track_for(boss, 1), "{boss} P1");
            assert_eq!(
                track_for_boss(boss, 1, 1),
                track_for(boss, 2),
                "{boss} subphase"
            );
            assert_eq!(track_for_boss(boss, 2, 1), track_for(boss, 2), "{boss} P2");
        }

        assert_eq!(track_for_boss("Amaziah", 1, 1), track_for("Amaziah", 1));
        assert_eq!(LOBBY.effective_fade_in_ms(1_500), 1_500);
        assert_eq!(GILGAMESH_CLIMAX.effective_fade_in_ms(1_500), 1_000);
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
        assert_eq!(next_phase(gilgamesh_three), Some(GILGAMESH_CLIMAX));
        assert_eq!(next_phase(GILGAMESH_CLIMAX), Some(END_OF_TIME));

        for boss in ["M41D", "Oone", "Pandora"] {
            let phase_one = boss_track(boss).expect("boss P1");
            let phase_two = track_for(boss, 2).expect("boss P2");
            assert_eq!(
                next_phase(phase_one),
                Some(phase_two),
                "{boss} should warm sub-phase Phase 2"
            );
            assert_eq!(next_phase(phase_two), None, "{boss} P2 has no next phase");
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
        assert_eq!(track_ids.len(), 138);
        assert!(track_ids.iter().all(|id| is_youtube_id(id)));
        let mut folded: Vec<String> = track_ids.iter().map(|id| id.to_ascii_lowercase()).collect();
        folded.sort();
        folded.dedup();
        assert_eq!(folded.len(), track_ids.len());

        let boss_id_set: std::collections::HashSet<VideoId> =
            boss_tracks().map(|track| track.id).collect();
        for track in non_boss_tracks() {
            assert!(
                !boss_id_set.contains(track.id),
                "stage/non-boss track {} duplicates a boss video id",
                track.id
            );
        }

        let ordered = prefetch_order();
        assert_eq!(ordered.len(), track_ids.len());
        assert_eq!(ordered[0], LOBBY.id);
        let hall_early = StageId::HallOfBeginnings.tracks_for(StageTier::Early);
        assert_eq!(ordered[1], hall_early[0].id);
        assert_eq!(ordered[2], hall_early[1].id);
        assert_eq!(ordered[3], STAGE_EARLY[0].id);
        assert_eq!(ordered[2 + STAGE_EARLY.len()], INTERMISSION[0].id);
        let mut sorted_ordered = ordered;
        sorted_ordered.sort_unstable();
        let mut sorted_all = track_ids;
        sorted_all.sort_unstable();
        assert_eq!(sorted_ordered, sorted_all);

        let base_only = prefetch_order_for(false);
        assert_eq!(base_only.len(), 79);
        assert_eq!(base_only[0], LOBBY.id);
        assert_eq!(base_only[1], STAGE_EARLY[0].id);
        for redone in REDONE_STAGE_TRACKS {
            assert!(!base_only.contains(&redone.id));
        }

        let mut flagships = std::collections::HashSet::new();
        for stage_id in StageId::ALL {
            let early = stage_id.tracks_for(StageTier::Early);
            let middle = stage_id.tracks_for(StageTier::Middle);
            let late = stage_id.tracks_for(StageTier::Late);
            let mut stage_seen = std::collections::HashSet::new();
            for (tier, pool) in [
                (StageTier::Early, early),
                (StageTier::Middle, middle),
                (StageTier::Late, late),
            ] {
                assert!(
                    pool.len() >= 2,
                    "{stage_id:?} {tier:?} needs >=2 curated tracks for skip and revisit variety"
                );
                let unique: std::collections::HashSet<_> = pool.iter().copied().collect();
                assert_eq!(
                    unique.len(),
                    pool.len(),
                    "{stage_id:?} {tier:?} duplicate tracks"
                );
                assert!(
                    flagships.insert(pool[0]),
                    "{stage_id:?} {tier:?} flagship {} duplicates another stage flagship",
                    pool[0].id
                );
                for track in pool {
                    assert!(
                        stage_seen.insert(*track),
                        "{stage_id:?} {tier:?} repeats {} across tiers of the same stage",
                        track.id
                    );
                }
            }
        }
        assert_eq!(flagships.len(), StageId::COUNT * StageTier::COUNT);
        for redone in REDONE_STAGE_TRACKS {
            assert!(
                StageId::ALL.iter().any(|stage_id| {
                    StageTier::ALL
                        .iter()
                        .any(|tier| stage_id.tracks_for(*tier).contains(redone))
                }),
                "redone stage track {} unused in stage playlists",
                redone.id,
            );
        }
    }

    #[test]
    fn cache_window_computes_unions_and_margins() {
        let corus = cache_window("_ysPpT7-f4o");
        assert_eq!(
            corus,
            CacheWindow {
                start_ms: 6_920 - TRIM_MARGIN_MS,
                end_ms: 388_004 + TRIM_MARGIN_MS,
            }
        );
        assert!(corus.covers(track_for("Corus", 1).unwrap().needed_window()));
        assert!(corus.covers(track_for("Corus", 2).unwrap().needed_window()));

        let elijah = cache_window("AiHXaMT9x7s");
        assert_eq!(
            elijah,
            CacheWindow {
                start_ms: 384_430 - TRIM_MARGIN_MS,
                end_ms: 478_583 + TRIM_MARGIN_MS,
            }
        );

        let pandora = cache_window("BQ9KWyufjCU");
        assert_eq!(
            pandora,
            CacheWindow {
                start_ms: 8_200 - TRIM_MARGIN_MS,
                end_ms: 295_255 + TRIM_MARGIN_MS,
            }
        );
        assert!(pandora.covers(track_for("Pandora", 1).unwrap().needed_window()));

        let exalted = cache_window("FLK0pr3r3XA");
        assert_eq!(
            exalted,
            CacheWindow {
                start_ms: 5_800 - TRIM_MARGIN_MS,
                end_ms: 414_934 + TRIM_MARGIN_MS,
            }
        );
        assert!(
            exalted.covers(StageId::LostElysia.tracks_for(StageTier::Early)[0].needed_window())
        );
        assert!(
            exalted.covers(StageId::LostElysia.tracks_for(StageTier::Middle)[1].needed_window())
        );

        let razormind = cache_window("_Fl_LJBixfg");
        assert_eq!(
            razormind,
            CacheWindow {
                start_ms: 86_000 - TRIM_MARGIN_MS,
                end_ms: 226_886 + TRIM_MARGIN_MS,
            }
        );
        assert_eq!(cache_window("unknown0000"), CacheWindow::FULL);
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
        assert_eq!(track_by_id(GILGAMESH_CLIMAX.id), Some(GILGAMESH_CLIMAX));
        for track in non_boss_tracks() {
            assert_eq!(track_by_id(track.id).map(|found| found.id), Some(track.id));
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
        const { assert!(GILGAMESH_CLIMAX.is_looping) };
        assert_track_invariants(GILGAMESH_CLIMAX, "Gilgamesh climax");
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

    #[test]
    fn every_boss_track_has_pre_start_margin_and_active_bosses_pre_cue() {
        for &(boss, phases) in TRACKS {
            for (phase_index, track) in phases.iter().enumerate() {
                assert!(
                    track.lead_in_ms >= track.fade_in_ms + 600,
                    "{boss} phase {} fades in too late: lead={} fade={}",
                    phase_index + 1,
                    track.lead_in_ms,
                    track.fade_in_ms
                );
            }
        }
        const { assert!(GILGAMESH_CLIMAX.lead_in_ms >= GILGAMESH_CLIMAX.fade_in_ms + 600) };

        for boss in [
            "Amaziah",
            "AntKing",
            "AntKingPhase2",
            "BlackLily",
            "Bravera",
            "BraveraPhase2",
            "BuffNoob",
            "ConeHead",
            "ConeHeadPhase2",
            "Corus",
            "CorusPhase2",
            "DarkMouth",
            "DoctorBeefcake",
            "ERNASlicer",
            "FlyLord",
            "Gilgamesh",
            "GilgameshPhase2",
            "GilgameshPhase3",
            "GoldenGrouch",
            "Gravetender",
            "Hakli",
            "JackedPumpkin",
            "JimBringer",
            "JimBringerPhase2",
            "JimBringerPhase3",
            "Kakarot",
            "Kodama",
            "M41D",
            "ManalyteAncient",
            "ManalyteAncientPhase2",
            "Maxipuss",
            "Mephiel",
            "MephielPhase2",
            "Middleman",
            "Nan",
            "NeoPilot",
            "OnyxPilot",
            "Oone",
            "Pandora",
            "Pride",
            "QueenBug",
            "QueenVolt",
            "Steven",
            "Yuki",
            "YukiPhase2",
            "Zaveah",
        ] {
            let phase = phase_number(boss);
            let track = track_for(boss, phase).expect(boss);
            let cutscene = crate::music::timing::intro_duration_ms(boss);
            let min_hold = if phase > 1 {
                crate::music::timing::PHASE_NEXT_MIN_HOLD_MS
            } else {
                crate::music::timing::PHASE_ONE_MIN_HOLD_MS
            };
            let trigger =
                crate::music::timing::pre_cue_start_ms(cutscene, track.lead_in_ms, min_hold);
            assert!(
                trigger.is_some_and(|at| at < cutscene.expect("known cutscene")),
                "{boss} must pre-cue before cutscene ends (cutscene={cutscene:?}, lead={})",
                track.lead_in_ms
            );
        }
    }
}
