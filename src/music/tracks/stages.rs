use super::Track;

pub(crate) const LOBBY: Track = Track::looped("C6Ir95oKIzg", 22_610, 42_594, 313_051);

pub(crate) const INTERMISSION: &[Track] = &[
    Track::looped("so2jp2gtVnk", 0, 45_209, 174_807),
    Track::looped("M3S5hhvpDDg", 0, 87_454, 162_917),
    Track::looped("0-jvmh_lMXI", 17_360, 135_091, 214_052),
    Track::looped("fOzvP1I5tLU", 10_400, 208_843, 353_759),
];

pub(crate) const STAGE_EARLY: &[Track] = &[
    Track::looped("dSpYUpBYhwA", 20, 23_617, 128_879),
    Track::looped("VOvAN-b2nJI", 4_230, 24_179, 168_680),
    Track::looped("v3a2d4LxeVY", 11_830, 35_137, 204_026),
    Track::looped("aNq4t6ECNW4", 7_870, 57_577, 189_623),
    Track::looped("Okh-AFhiMaY", 134_100, 249_697, 345_697),
];

pub(crate) const STAGE_MIDDLE: &[Track] = &[
    Track::looped("s_n5FREXbhc", 3_390, 132_332, 166_621),
    Track::looped("lvPTvb5yKeo", 18_800, 106_968, 177_995),
    Track::looped("0OAPf23pw8g", 1_600, 31_987, 170_783),
    Track::looped("zW3pe375HR0", 9_760, 118_601, 380_040),
    Track::looped("wPbiCNlBVZ0", 640, 139_849, 294_928),
];

pub(crate) const STAGE_LATE: &[Track] = &[
    Track::looped("n_Bcd9GL66s", 65_290, 137_440, 329_440),
    Track::looped("ysPtBjY8o_A", 2_180, 33_421, 76_088),
    Track::looped("DR9fDT0T_H8", 33_780, 81_993, 301_313),
    Track::looped("IYk5sZJxFtM", 880, 83_757, 187_142),
    Track::looped("AiHXaMT9x7s", 384_430, 406_583, 478_583),
];

pub(crate) const BRINGER_DESERT: Track = Track::looped("yVXwqsJHHFA", 400, 119_842, 176_337);
pub(crate) const JIM_ENDING: Track = Track::one_shot("6lCwwTUl2d0", 406_590, 483_760);
pub(crate) const END_OF_TIME: Track = Track::looped("1Yl9jtK8fc4", 280, 30_689, 62_201);
pub(crate) const GILGAMESH_CLIMAX: Track =
    Track::looped("fmuyHQHXlxA", 14_000, 55_407, 271_407).with_entry(3_300, 1_000);

const TRACK_SCATTERED_AND_LOST: Track = Track::looped("0etenwnI1wo", 0, 216_689, 314_648);
const TRACK_COPIED_CITY: Track = Track::looped("bwsRRx69mOE", 800, 59_507, 161_780);
const TRACK_BIRTH_OF_A_WISH: Track = Track::looped("xDiKoRfelnU", 900, 61_672, 200_467);
const TRACK_DEREZZED: Track = Track::looped("m4lkg-vdsgY", 1_100, 59_179, 98_177);
const TRACK_THE_CYBER_GRIND: Track = Track::looped("e9EqU9y69vU", 100, 15_743, 273_427);
const TRACK_AIR: Track = Track::looped("BR9LWCpVnzs", 0, 27_904, 137_006);
const TRACK_THE_REBEL_PATH: Track = Track::looped("EegPbRtmzXY", 500, 71_350, 178_016);
const TRACK_CYBERS_WORLD: Track = Track::looped("EM8WM9hUFO8", 0, 20_317, 157_753);
const TRACK_CONCEPT_OF_LOVE: Track = Track::looped("bN02S54hHI4", 100, 73_654, 172_021);
const TRACK_KILLER_QUEEN: Track = Track::looped("XR2QQMfeJbg", 0, 45_999, 99_332);
const TRACK_CP_VIOLATION: Track = Track::looped("2ZwDAGPx1fA", 100, 30_677, 59_512);
const TRACK_VORTAL_COMBAT: Track = Track::looped("T33aDfHzmpc", 100, 32_535, 168_278);
const TRACK_RAZORMIND: Track = Track::looped("_Fl_LJBixfg", 86_000, 175_977, 226_886);
const TRACK_ADRENALINE_GUITAR: Track = Track::looped("ps6UfOBAJN0", 4_000, 34_354, 78_662);
const TRACK_LIGHTS_CAMERA_ACTION: Track = Track::looped("PvuYSybooLg", 700, 56_317, 136_317);
const TRACK_DUNE_ETERNAL: Track = Track::looped("LApHljz629M", 0, 89_049, 222_977);
const TRACK_SANDS_OF_TIDE: Track = Track::looped("57_w7YocZpk", 0, 35_712, 150_912);
const TRACK_DANSE_MACABRE: Track = Track::looped("AjGb1w88Lr0", 50, 38_429, 142_733);
const TRACK_THE_GRIMM_TROUPE: Track = Track::looped("qmsjvBivRkU", 400, 54_113, 119_256);
const TRACK_NIGHTMARE_KING: Track = Track::looped("GGhZsiRCvYc", 0, 79_680, 152_602);
const TRACK_DEEP_BLUE: Track = Track::looped("CzTCqW89Pxs", 600, 95_086, 232_417);
const TRACK_ANTARCTIC_OSCILLATION: Track = Track::looped("8KmiS1VyUgA", 200, 167_950, 271_242);
const TRACK_SCOURGE_OF_THE_UNIVERSE: Track = Track::looped("-Syn1mJVt7U", 100, 75_024, 282_182);
const TRACK_THE_EXALTED_EARLY: Track = Track::looped("FLK0pr3r3XA", 5_800, 45_204, 191_180);
const TRACK_THE_EXALTED_COMBAT: Track = Track::looped("FLK0pr3r3XA", 255_000, 276_941, 414_934);
const TRACK_THE_UNSEEN_ONES: Track = Track::looped("6NBl9NXBT3g", 200, 19_981, 194_903);
const TRACK_RAIN_FORMERLY_PURPLE: Track = Track::looped("EGXPAoyP_cg", 250, 83_870, 142_947);
const TRACK_A_LONG_FALL: Track = Track::looped("4W2UVwG55Fs", 3_300, 5_465, 138_171);
const TRACK_GLORY: Track = Track::looped("kzbbO_lyZ94", 0, 14_512, 69_370);
const TRACK_CASTLE_VEIN: Track = Track::looped("AX9pqyjYZBM", 0, 76_997, 236_997);
const TRACK_WORLD_LOOKS_RED: Track = Track::looped("OR6olLu61u8", 50, 24_752, 195_419);
const TRACK_THE_TRAGIC_PRINCE: Track = Track::looped("hGUJcqxbRLo", 800, 25_419, 236_172);
const TRACK_WRETCHED_WEAPONRY: Track = Track::looped("wanAbsG1o0I", 800, 19_435, 391_849);
const TRACK_ALTARS_OF_APOSTASY: Track = Track::looped("m5ra-w1xct8", 0, 44_048, 160_848);
const TRACK_ONLY_THING_THEY_FEAR: Track = Track::looped("kpnW68Q8ltc", 300, 30_700, 161_186);
const TRACK_CONTACT_WITH_YOU: Track = Track::looped("aCu93MKq7ec", 16_000, 43_893, 148_967);
const TRACK_WAR_WITHOUT_REASON: Track = Track::looped("Elj4zDLqJvw", 0, 318_113, 394_114);

pub(crate) const REDONE_STAGE_TRACKS: &[Track] = &[
    TRACK_SCATTERED_AND_LOST,
    TRACK_COPIED_CITY,
    TRACK_DEREZZED,
    TRACK_CYBERS_WORLD,
    TRACK_CP_VIOLATION,
    TRACK_LIGHTS_CAMERA_ACTION,
    TRACK_DUNE_ETERNAL,
    TRACK_DANSE_MACABRE,
    TRACK_DEEP_BLUE,
    TRACK_THE_EXALTED_EARLY,
    TRACK_RAIN_FORMERLY_PURPLE,
    TRACK_CASTLE_VEIN,
    TRACK_THE_TRAGIC_PRINCE,
    TRACK_WRETCHED_WEAPONRY,
    TRACK_WORLD_LOOKS_RED,
    TRACK_AIR,
    TRACK_CONCEPT_OF_LOVE,
    TRACK_VORTAL_COMBAT,
    TRACK_SANDS_OF_TIDE,
    TRACK_THE_GRIMM_TROUPE,
    TRACK_ANTARCTIC_OSCILLATION,
    TRACK_THE_EXALTED_COMBAT,
    TRACK_A_LONG_FALL,
    TRACK_CONTACT_WITH_YOU,
    TRACK_ALTARS_OF_APOSTASY,
    TRACK_BIRTH_OF_A_WISH,
    TRACK_THE_CYBER_GRIND,
    TRACK_THE_REBEL_PATH,
    TRACK_KILLER_QUEEN,
    TRACK_RAZORMIND,
    TRACK_ADRENALINE_GUITAR,
    TRACK_NIGHTMARE_KING,
    TRACK_SCOURGE_OF_THE_UNIVERSE,
    TRACK_THE_UNSEEN_ONES,
    TRACK_GLORY,
    TRACK_ONLY_THING_THEY_FEAR,
    TRACK_WAR_WITHOUT_REASON,
];

const HALL_EARLY: &[Track] = &[TRACK_SCATTERED_AND_LOST, STAGE_EARLY[4]];
const HALL_MID: &[Track] = &[TRACK_A_LONG_FALL, STAGE_MIDDLE[4]];
const HALL_LATE: &[Track] = &[TRACK_GLORY, STAGE_LATE[1]];

const COPIED_EARLY: &[Track] = &[TRACK_COPIED_CITY, STAGE_EARLY[2]];
const COPIED_MID: &[Track] = &[TRACK_WRETCHED_WEAPONRY, STAGE_MIDDLE[3]];
const COPIED_LATE: &[Track] = &[TRACK_BIRTH_OF_A_WISH, STAGE_LATE[1]];

const CITADEL_EARLY: &[Track] = &[TRACK_DEREZZED, STAGE_EARLY[3]];
const CITADEL_MID: &[Track] = &[TRACK_AIR, STAGE_MIDDLE[2]];
const CITADEL_LATE: &[Track] = &[TRACK_THE_CYBER_GRIND, STAGE_LATE[0]];

const PROTO_EARLY: &[Track] = &[TRACK_DEEP_BLUE, STAGE_EARLY[2]];
const PROTO_MID: &[Track] = &[TRACK_AIR, STAGE_MIDDLE[2]];
const PROTO_LATE: &[Track] = &[TRACK_THE_REBEL_PATH, STAGE_LATE[0]];

const HUB_EARLY: &[Track] = &[TRACK_CYBERS_WORLD, STAGE_EARLY[3]];
const HUB_MID: &[Track] = &[TRACK_CONCEPT_OF_LOVE, STAGE_MIDDLE[4]];
const HUB_LATE: &[Track] = &[TRACK_KILLER_QUEEN, STAGE_LATE[2]];

const BIGCITY_EARLY: &[Track] = &[TRACK_CP_VIOLATION, STAGE_EARLY[4]];
const BIGCITY_MID: &[Track] = &[TRACK_VORTAL_COMBAT, STAGE_MIDDLE[3]];
const BIGCITY_LATE: &[Track] = &[TRACK_RAZORMIND, STAGE_LATE[3]];

const FUNCFLAT_EARLY: &[Track] = &[TRACK_LIGHTS_CAMERA_ACTION, STAGE_EARLY[0]];
const FUNCFLAT_MID: &[Track] = &[TRACK_VORTAL_COMBAT, STAGE_MIDDLE[1]];
const FUNCFLAT_LATE: &[Track] = &[TRACK_ADRENALINE_GUITAR, STAGE_LATE[2]];

const CARCON_EARLY: &[Track] = &[TRACK_LIGHTS_CAMERA_ACTION, STAGE_EARLY[3]];
const CARCON_MID: &[Track] = &[TRACK_CONCEPT_OF_LOVE, STAGE_MIDDLE[4]];
const CARCON_LATE: &[Track] = &[TRACK_RAZORMIND, STAGE_LATE[2]];

const BALBOA_EARLY: &[Track] = &[TRACK_DUNE_ETERNAL, STAGE_EARLY[0], STAGE_EARLY[1]];
const BALBOA_MID: &[Track] = &[TRACK_SANDS_OF_TIDE, STAGE_MIDDLE[0]];
const BALBOA_LATE: &[Track] = &[TRACK_WAR_WITHOUT_REASON, STAGE_LATE[3]];

const HALLOW_EARLY: &[Track] = &[TRACK_DANSE_MACABRE, STAGE_EARLY[4]];
const HALLOW_MID: &[Track] = &[TRACK_THE_GRIMM_TROUPE, STAGE_MIDDLE[1]];
const HALLOW_LATE: &[Track] = &[TRACK_NIGHTMARE_KING, STAGE_LATE[4]];

const MINES_EARLY: &[Track] = &[TRACK_DEEP_BLUE, STAGE_EARLY[2]];
const MINES_MID: &[Track] = &[TRACK_ANTARCTIC_OSCILLATION, STAGE_MIDDLE[2]];
const MINES_LATE: &[Track] = &[TRACK_SCOURGE_OF_THE_UNIVERSE, STAGE_LATE[1]];

const ELYSIA_EARLY: &[Track] = &[TRACK_THE_EXALTED_EARLY, STAGE_EARLY[2]];
const ELYSIA_MID: &[Track] = &[TRACK_THE_EXALTED_COMBAT, STAGE_MIDDLE[4]];
const ELYSIA_LATE: &[Track] = &[TRACK_THE_UNSEEN_ONES, STAGE_LATE[1]];

const HEVEN_EARLY: &[Track] = &[TRACK_RAIN_FORMERLY_PURPLE, STAGE_EARLY[1]];
const HEVEN_MID: &[Track] = &[TRACK_A_LONG_FALL, STAGE_MIDDLE[4]];
const HEVEN_LATE: &[Track] = &[TRACK_GLORY, STAGE_LATE[1]];

const CALAMITY_EARLY: &[Track] = &[TRACK_CASTLE_VEIN, STAGE_EARLY[4]];
const CALAMITY_MID: &[Track] = &[TRACK_WORLD_LOOKS_RED, STAGE_MIDDLE[0]];
const CALAMITY_LATE: &[Track] = &[TRACK_ALTARS_OF_APOSTASY, STAGE_LATE[4]];

const CALAMITY2_EARLY: &[Track] = &[TRACK_THE_TRAGIC_PRINCE, STAGE_EARLY[4]];
const CALAMITY2_MID: &[Track] = &[TRACK_CASTLE_VEIN, STAGE_MIDDLE[0]];
const CALAMITY2_LATE: &[Track] = &[TRACK_ALTARS_OF_APOSTASY, STAGE_LATE[0]];

const ALTAR_EARLY: &[Track] = &[TRACK_WRETCHED_WEAPONRY, STAGE_EARLY[4]];
const ALTAR_MID: &[Track] = &[TRACK_ALTARS_OF_APOSTASY, STAGE_MIDDLE[0]];
const ALTAR_LATE: &[Track] = &[TRACK_ONLY_THING_THEY_FEAR, STAGE_LATE[3]];

const GROUNDZERO_EARLY: &[Track] = &[TRACK_WORLD_LOOKS_RED, STAGE_EARLY[0]];
const GROUNDZERO_MID: &[Track] = &[TRACK_ALTARS_OF_APOSTASY, STAGE_MIDDLE[0]];
const GROUNDZERO_LATE: &[Track] = &[TRACK_ONLY_THING_THEY_FEAR, STAGE_LATE[3]];

const MOTHERSHIP_EARLY: &[Track] = &[TRACK_AIR, BRINGER_DESERT];
const MOTHERSHIP_MID: &[Track] = &[TRACK_CONTACT_WITH_YOU, BRINGER_DESERT];
const MOTHERSHIP_LATE: &[Track] = &[TRACK_WAR_WITHOUT_REASON, BRINGER_DESERT];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum StageTier {
    Early,
    Middle,
    Late,
}

impl StageTier {
    pub(crate) const COUNT: usize = 3;

    #[cfg(test)]
    pub(crate) const ALL: [StageTier; StageTier::COUNT] =
        [StageTier::Early, StageTier::Middle, StageTier::Late];

    pub(crate) const fn index(self) -> usize {
        match self {
            StageTier::Early => 0,
            StageTier::Middle => 1,
            StageTier::Late => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum StageId {
    HallOfBeginnings,
    CopiedCity,
    GeometricCitadel,
    ProtoColony,
    VrcHub,
    GmBigCity,
    GmFuncFlat,
    GmCarCon,
    BalboaRuins,
    Hallow,
    HalramMines,
    LostElysia,
    OuterHeven,
    CalamityPalace,
    CalamityPalace2,
    AltarOfDestruction,
    GroundZero,
    BringerMothership,
}

impl StageId {
    pub(crate) const COUNT: usize = 18;

    #[cfg(test)]
    pub(crate) const ALL: [StageId; StageId::COUNT] = [
        StageId::HallOfBeginnings,
        StageId::CopiedCity,
        StageId::GeometricCitadel,
        StageId::ProtoColony,
        StageId::VrcHub,
        StageId::GmBigCity,
        StageId::GmFuncFlat,
        StageId::GmCarCon,
        StageId::BalboaRuins,
        StageId::Hallow,
        StageId::HalramMines,
        StageId::LostElysia,
        StageId::OuterHeven,
        StageId::CalamityPalace,
        StageId::CalamityPalace2,
        StageId::AltarOfDestruction,
        StageId::GroundZero,
        StageId::BringerMothership,
    ];

    pub(crate) fn from_normalized(normalized: &str) -> Option<StageId> {
        match normalized {
            "hallofbeginnings" | "map1" => Some(StageId::HallOfBeginnings),
            "copiedcity" => Some(StageId::CopiedCity),
            "geometriccitadel" => Some(StageId::GeometricCitadel),
            "protocolony" => Some(StageId::ProtoColony),
            "vrchub" | "vrchathub" => Some(StageId::VrcHub),
            "gmbigcity" | "gmbigcity2" => Some(StageId::GmBigCity),
            "gmfuncflat" | "gmfuncflat3" => Some(StageId::GmFuncFlat),
            "gmcarcon" | "carcon" => Some(StageId::GmCarCon),
            "balboaruins" => Some(StageId::BalboaRuins),
            "hallow" => Some(StageId::Hallow),
            "halrammines" | "crystalmines" => Some(StageId::HalramMines),
            "lostelysia" => Some(StageId::LostElysia),
            "outerheven" | "outerheaven" => Some(StageId::OuterHeven),
            "calamitypalace" => Some(StageId::CalamityPalace),
            "calamitypalace2" | "calamitypalacev2" | "calpalace" => Some(StageId::CalamityPalace2),
            "altarofdestruction" | "altardest" => Some(StageId::AltarOfDestruction),
            "groundzero" => Some(StageId::GroundZero),
            "bringermothership" => Some(StageId::BringerMothership),
            _ => None,
        }
    }

    pub(crate) const fn index(self) -> usize {
        match self {
            StageId::HallOfBeginnings => 0,
            StageId::CopiedCity => 1,
            StageId::GeometricCitadel => 2,
            StageId::ProtoColony => 3,
            StageId::VrcHub => 4,
            StageId::GmBigCity => 5,
            StageId::GmFuncFlat => 6,
            StageId::GmCarCon => 7,
            StageId::BalboaRuins => 8,
            StageId::Hallow => 9,
            StageId::HalramMines => 10,
            StageId::LostElysia => 11,
            StageId::OuterHeven => 12,
            StageId::CalamityPalace => 13,
            StageId::CalamityPalace2 => 14,
            StageId::AltarOfDestruction => 15,
            StageId::GroundZero => 16,
            StageId::BringerMothership => 17,
        }
    }

    pub(crate) const fn tracks_for(self, tier: StageTier) -> &'static [Track] {
        match (self, tier) {
            (StageId::HallOfBeginnings, StageTier::Early) => HALL_EARLY,
            (StageId::HallOfBeginnings, StageTier::Middle) => HALL_MID,
            (StageId::HallOfBeginnings, StageTier::Late) => HALL_LATE,
            (StageId::CopiedCity, StageTier::Early) => COPIED_EARLY,
            (StageId::CopiedCity, StageTier::Middle) => COPIED_MID,
            (StageId::CopiedCity, StageTier::Late) => COPIED_LATE,
            (StageId::GeometricCitadel, StageTier::Early) => CITADEL_EARLY,
            (StageId::GeometricCitadel, StageTier::Middle) => CITADEL_MID,
            (StageId::GeometricCitadel, StageTier::Late) => CITADEL_LATE,
            (StageId::ProtoColony, StageTier::Early) => PROTO_EARLY,
            (StageId::ProtoColony, StageTier::Middle) => PROTO_MID,
            (StageId::ProtoColony, StageTier::Late) => PROTO_LATE,
            (StageId::VrcHub, StageTier::Early) => HUB_EARLY,
            (StageId::VrcHub, StageTier::Middle) => HUB_MID,
            (StageId::VrcHub, StageTier::Late) => HUB_LATE,
            (StageId::GmBigCity, StageTier::Early) => BIGCITY_EARLY,
            (StageId::GmBigCity, StageTier::Middle) => BIGCITY_MID,
            (StageId::GmBigCity, StageTier::Late) => BIGCITY_LATE,
            (StageId::GmFuncFlat, StageTier::Early) => FUNCFLAT_EARLY,
            (StageId::GmFuncFlat, StageTier::Middle) => FUNCFLAT_MID,
            (StageId::GmFuncFlat, StageTier::Late) => FUNCFLAT_LATE,
            (StageId::GmCarCon, StageTier::Early) => CARCON_EARLY,
            (StageId::GmCarCon, StageTier::Middle) => CARCON_MID,
            (StageId::GmCarCon, StageTier::Late) => CARCON_LATE,
            (StageId::BalboaRuins, StageTier::Early) => BALBOA_EARLY,
            (StageId::BalboaRuins, StageTier::Middle) => BALBOA_MID,
            (StageId::BalboaRuins, StageTier::Late) => BALBOA_LATE,
            (StageId::Hallow, StageTier::Early) => HALLOW_EARLY,
            (StageId::Hallow, StageTier::Middle) => HALLOW_MID,
            (StageId::Hallow, StageTier::Late) => HALLOW_LATE,
            (StageId::HalramMines, StageTier::Early) => MINES_EARLY,
            (StageId::HalramMines, StageTier::Middle) => MINES_MID,
            (StageId::HalramMines, StageTier::Late) => MINES_LATE,
            (StageId::LostElysia, StageTier::Early) => ELYSIA_EARLY,
            (StageId::LostElysia, StageTier::Middle) => ELYSIA_MID,
            (StageId::LostElysia, StageTier::Late) => ELYSIA_LATE,
            (StageId::OuterHeven, StageTier::Early) => HEVEN_EARLY,
            (StageId::OuterHeven, StageTier::Middle) => HEVEN_MID,
            (StageId::OuterHeven, StageTier::Late) => HEVEN_LATE,
            (StageId::CalamityPalace, StageTier::Early) => CALAMITY_EARLY,
            (StageId::CalamityPalace, StageTier::Middle) => CALAMITY_MID,
            (StageId::CalamityPalace, StageTier::Late) => CALAMITY_LATE,
            (StageId::CalamityPalace2, StageTier::Early) => CALAMITY2_EARLY,
            (StageId::CalamityPalace2, StageTier::Middle) => CALAMITY2_MID,
            (StageId::CalamityPalace2, StageTier::Late) => CALAMITY2_LATE,
            (StageId::AltarOfDestruction, StageTier::Early) => ALTAR_EARLY,
            (StageId::AltarOfDestruction, StageTier::Middle) => ALTAR_MID,
            (StageId::AltarOfDestruction, StageTier::Late) => ALTAR_LATE,
            (StageId::GroundZero, StageTier::Early) => GROUNDZERO_EARLY,
            (StageId::GroundZero, StageTier::Middle) => GROUNDZERO_MID,
            (StageId::GroundZero, StageTier::Late) => GROUNDZERO_LATE,
            (StageId::BringerMothership, StageTier::Early) => MOTHERSHIP_EARLY,
            (StageId::BringerMothership, StageTier::Middle) => MOTHERSHIP_MID,
            (StageId::BringerMothership, StageTier::Late) => MOTHERSHIP_LATE,
        }
    }
}

pub(super) fn non_boss_tracks() -> impl Iterator<Item = Track> {
    [LOBBY, BRINGER_DESERT, JIM_ENDING, END_OF_TIME]
        .into_iter()
        .chain(INTERMISSION.iter().copied())
        .chain(STAGE_EARLY.iter().copied())
        .chain(STAGE_MIDDLE.iter().copied())
        .chain(STAGE_LATE.iter().copied())
        .chain(REDONE_STAGE_TRACKS.iter().copied())
}
