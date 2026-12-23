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

const TRACK_RESTORING_THE_LIGHT: Track = Track::looped("DcuEVjS6urk", 0, 26_998, 74_274);
const TRACK_REACH_FOR_THE_SUMMIT: Track = Track::looped("iDVM9KED46Q", 650, 12_787, 492_787);
const TRACK_DECISIVE_BATTLE_II: Track = Track::looped("-atmoakW2W8", 400, 15_902, 191_515);
const TRACK_COPIED_CITY: Track = Track::looped("bwsRRx69mOE", 800, 59_507, 161_780);
const TRACK_CITY_RUINS: Track = Track::looped("LC5HsZt4oNc", 7_000, 21_302, 266_102);
const TRACK_WRETCHED_WEAPONRY: Track = Track::looped("wanAbsG1o0I", 800, 19_435, 391_849);
const TRACK_SONG_OF_THE_ANCIENTS: Track = Track::looped("wgwDwu7uxF8", 800, 20_993, 236_132);
const TRACK_DEREZZED: Track = Track::looped("m4lkg-vdsgY", 1_100, 59_179, 98_177);
const TRACK_END_OF_LINE: Track = Track::looped("NOMa56y_Was", 700, 66_871, 145_238);
const TRACK_AIR: Track = Track::looped("BR9LWCpVnzs", 0, 27_904, 137_006);
const TRACK_ROLLER_MOBSTER: Track = Track::looped("qFfybn_W8Ak", 38_000, 56_034, 198_477);
const TRACK_HYDROGEN: Track = Track::looped("SNE2oCZH_4k", 100, 71_657, 231_657);
const TRACK_MAKE_THIS_RIGHT: Track = Track::looped("1CGMk_roNaE", 50, 92_393, 186_511);
const TRACK_THE_REBEL_PATH: Track = Track::looped("EegPbRtmzXY", 500, 71_350, 178_016);
const TRACK_LIGHTS_CAMERA_ACTION: Track = Track::looped("PvuYSybooLg", 700, 56_317, 136_317);
const TRACK_CONCEPT_OF_LOVE: Track = Track::looped("bN02S54hHI4", 100, 73_654, 172_021);
const TRACK_LIFE_WILL_CHANGE: Track = Track::looped("nYEXlKdDhSU", 0, 45_577, 161_941);
const TRACK_CP_VIOLATION: Track = Track::looped("2ZwDAGPx1fA", 100, 30_677, 59_512);
const TRACK_VORTAL_COMBAT: Track = Track::looped("T33aDfHzmpc", 100, 32_535, 168_278);
const TRACK_RAZORMIND: Track = Track::looped("_Fl_LJBixfg", 86_000, 175_977, 226_886);
const TRACK_PLAYING_WITH_DANGER: Track = Track::looped("NWbySk6Vp84", 100, 70_005, 185_199);
const TRACK_ROBOTS: Track = Track::looped("41Y1XbXGX4o", 30_000, 70_067, 154_165);
const TRACK_MEDIC: Track = Track::looped("-6NQx4WRRg0", 250, 33_792, 127_898);
const TRACK_ADRENALINE_GUITAR: Track = Track::looped("ps6UfOBAJN0", 4_000, 34_354, 78_662);
const TRACK_HOT_PURSUIT: Track = Track::looped("Sj638HZS5L8", 1_200, 76_981, 139_589);
const TRACK_MUTE_CITY: Track = Track::looped("3nVbUd3E5DM", 300, 10_210, 180_657);
const TRACK_ROOFTOP_RUN: Track = Track::looped("xnTyqig1R7I", 500, 27_659, 213_601);
const TRACK_BIG_BLUE: Track = Track::looped("QcS6p6Z2fr0", 400, 84_139, 217_997);
const TRACK_DAYS_MOTHER_WAS_THERE: Track = Track::looped("-gWGNqGDAyA", 400, 23_125, 144_292);
const TRACK_GERUDO_VALLEY: Track = Track::looped("8cuv2fXQ9_M", 200, 34_345, 134_990);
const TRACK_RIVERS_IN_THE_DESERT: Track = Track::looped("0k87HrWBIiM", 450, 49_001, 285_313);
const TRACK_YOUR_CONTRACT_EXPIRED: Track = Track::looped("IrzjCwHbwF0", 150, 119_906, 205_067);
const TRACK_THE_GRIMM_TROUPE: Track = Track::looped("qmsjvBivRkU", 400, 54_113, 119_256);
const TRACK_NIGHTMARE_KING: Track = Track::looped("GGhZsiRCvYc", 0, 79_680, 152_602);
const TRACK_RESURRECTIONS: Track = Track::looped("1rwAvUvvQzQ", 75_000, 154_614, 261_281);
const TRACK_ANTARCTIC_OSCILLATION: Track = Track::looped("8KmiS1VyUgA", 200, 167_950, 271_242);
const TRACK_DANCE_OF_DREADNOUGHT: Track = Track::looped("JWuBGjHRxtI", 50, 52_083, 116_416);
const TRACK_THE_EXALTED_EARLY: Track = Track::looped("FLK0pr3r3XA", 5_800, 45_204, 191_180);
const TRACK_THE_EXALTED_COMBAT: Track = Track::looped("FLK0pr3r3XA", 255_000, 276_941, 414_934);
const TRACK_THE_KING_AND_THE_BULL: Track = Track::looped("NOJwOmiKavY", 1_000, 82_099, 155_143);
const TRACK_THE_UNSEEN_ONES: Track = Track::looped("6NBl9NXBT3g", 200, 19_981, 194_903);
const TRACK_RAIN_FORMERLY_PURPLE: Track = Track::looped("EGXPAoyP_cg", 250, 83_870, 142_947);
const TRACK_YOU_WILL_KNOW_OUR_NAMES: Track = Track::looped("5aPA7gBY1ek", 100, 19_021, 253_825);
const TRACK_DRACULAS_CASTLE: Track = Track::looped("cyWTgLf-piE", 750, 43_123, 101_370);
const TRACK_CLOCK_TOWER: Track = Track::looped("fZ1Pk8HBYJU", 14_000, 104_649, 247_126);
const TRACK_BLOODY_TEARS: Track = Track::looped("f6cvU6r5jaI", 50, 5_161, 142_111);
const TRACK_THE_TRAGIC_PRINCE: Track = Track::looped("hGUJcqxbRLo", 800, 25_419, 236_172);
const TRACK_THE_13TH_STRUGGLE: Track = Track::looped("dAAnOQxL5HI", 350, 6_690, 102_701);
const TRACK_RAGE_AWAKENED: Track = Track::looped("Aa7SyxcKTbs", 550, 21_345, 201_534);
const TRACK_HYRULE_CASTLE: Track = Track::looped("ieSz7F8MgqA", 10_000, 110_622, 232_804);
const TRACK_THE_OPENED_WAY: Track = Track::looped("cS1yK05dty0", 300, 17_826, 76_916);
const TRACK_THE_AIRBUSTER: Track = Track::looped("9jK4Lp63L1M", 600, 51_597, 283_923);
const TRACK_MAGMOOR_CAVERNS: Track = Track::looped("QQCZIb0fbt8", 150, 16_650, 146_187);
const TRACK_THROUGH_ASPHODEL: Track = Track::looped("qwaxTo2cy0w", 60_000, 159_105, 248_335);
const TRACK_BFG_DIVISION: Track = Track::looped("QHRuTYtSbJQ", 3_500, 121_442, 220_539);
const TRACK_ONLY_THING_THEY_FEAR: Track = Track::looped("kpnW68Q8ltc", 300, 30_700, 161_186);
const TRACK_SUICIDE_MISSION: Track = Track::looped("VTsD2FjmLsw", 55_000, 82_743, 218_146);
const TRACK_ABANDON_SHIP: Track = Track::looped("R3vQj9ECtcU", 700, 51_614, 195_552);
const TRACK_MJOLNIR_MIX: Track = Track::looped("Qz7EhV4t4Es", 58_000, 79_084, 206_230);
const TRACK_TURBO_KILLER: Track = Track::looped("wy9r2qeouiQ", 100, 10_987, 185_478);

pub(crate) const REDONE_STAGE_TRACKS: &[Track] = &[
    TRACK_RESTORING_THE_LIGHT,
    TRACK_COPIED_CITY,
    TRACK_CITY_RUINS,
    TRACK_DEREZZED,
    TRACK_END_OF_LINE,
    TRACK_HYDROGEN,
    TRACK_LIGHTS_CAMERA_ACTION,
    TRACK_CP_VIOLATION,
    TRACK_PLAYING_WITH_DANGER,
    TRACK_MUTE_CITY,
    TRACK_DAYS_MOTHER_WAS_THERE,
    TRACK_YOUR_CONTRACT_EXPIRED,
    TRACK_RESURRECTIONS,
    TRACK_THE_EXALTED_EARLY,
    TRACK_RAIN_FORMERLY_PURPLE,
    TRACK_DRACULAS_CASTLE,
    TRACK_THE_TRAGIC_PRINCE,
    TRACK_HYRULE_CASTLE,
    TRACK_MAGMOOR_CAVERNS,
    TRACK_THROUGH_ASPHODEL,
    TRACK_SUICIDE_MISSION,
    TRACK_REACH_FOR_THE_SUMMIT,
    TRACK_WRETCHED_WEAPONRY,
    TRACK_AIR,
    TRACK_MAKE_THIS_RIGHT,
    TRACK_CONCEPT_OF_LOVE,
    TRACK_VORTAL_COMBAT,
    TRACK_ROBOTS,
    TRACK_ROOFTOP_RUN,
    TRACK_GERUDO_VALLEY,
    TRACK_THE_GRIMM_TROUPE,
    TRACK_ANTARCTIC_OSCILLATION,
    TRACK_THE_KING_AND_THE_BULL,
    TRACK_THE_EXALTED_COMBAT,
    TRACK_YOU_WILL_KNOW_OUR_NAMES,
    TRACK_CLOCK_TOWER,
    TRACK_THE_13TH_STRUGGLE,
    TRACK_THE_OPENED_WAY,
    TRACK_BFG_DIVISION,
    TRACK_ABANDON_SHIP,
    TRACK_DECISIVE_BATTLE_II,
    TRACK_SONG_OF_THE_ANCIENTS,
    TRACK_ROLLER_MOBSTER,
    TRACK_THE_REBEL_PATH,
    TRACK_LIFE_WILL_CHANGE,
    TRACK_RAZORMIND,
    TRACK_MEDIC,
    TRACK_ADRENALINE_GUITAR,
    TRACK_HOT_PURSUIT,
    TRACK_BIG_BLUE,
    TRACK_RIVERS_IN_THE_DESERT,
    TRACK_NIGHTMARE_KING,
    TRACK_DANCE_OF_DREADNOUGHT,
    TRACK_THE_UNSEEN_ONES,
    TRACK_BLOODY_TEARS,
    TRACK_RAGE_AWAKENED,
    TRACK_THE_AIRBUSTER,
    TRACK_ONLY_THING_THEY_FEAR,
    TRACK_MJOLNIR_MIX,
    TRACK_TURBO_KILLER,
];

const HALL_EARLY: &[Track] = &[STAGE_EARLY[4], TRACK_RESTORING_THE_LIGHT];
const HALL_MID: &[Track] = &[TRACK_REACH_FOR_THE_SUMMIT, TRACK_YOU_WILL_KNOW_OUR_NAMES];
const HALL_LATE: &[Track] = &[TRACK_DECISIVE_BATTLE_II, STAGE_LATE[1]];

const COPIED_EARLY: &[Track] = &[TRACK_COPIED_CITY, TRACK_CITY_RUINS];
const COPIED_MID: &[Track] = &[TRACK_WRETCHED_WEAPONRY, TRACK_THE_13TH_STRUGGLE];
const COPIED_LATE: &[Track] = &[TRACK_SONG_OF_THE_ANCIENTS, TRACK_RAGE_AWAKENED];

const CITADEL_EARLY: &[Track] = &[TRACK_DEREZZED, TRACK_END_OF_LINE];
const CITADEL_MID: &[Track] = &[TRACK_AIR, TRACK_MAKE_THIS_RIGHT];
const CITADEL_LATE: &[Track] = &[TRACK_ROLLER_MOBSTER, TRACK_TURBO_KILLER];

const PROTO_EARLY: &[Track] = &[TRACK_HYDROGEN, TRACK_END_OF_LINE];
const PROTO_MID: &[Track] = &[TRACK_MAKE_THIS_RIGHT, TRACK_AIR];
const PROTO_LATE: &[Track] = &[TRACK_THE_REBEL_PATH, TRACK_ROLLER_MOBSTER];

const HUB_EARLY: &[Track] = &[TRACK_LIGHTS_CAMERA_ACTION, TRACK_MUTE_CITY];
const HUB_MID: &[Track] = &[TRACK_CONCEPT_OF_LOVE, TRACK_ROOFTOP_RUN];
const HUB_LATE: &[Track] = &[TRACK_LIFE_WILL_CHANGE, TRACK_BIG_BLUE];

const BIGCITY_EARLY: &[Track] = &[TRACK_CP_VIOLATION, TRACK_PLAYING_WITH_DANGER];
const BIGCITY_MID: &[Track] = &[TRACK_VORTAL_COMBAT, TRACK_ROBOTS];
const BIGCITY_LATE: &[Track] = &[TRACK_RAZORMIND, TRACK_HOT_PURSUIT];

const FUNCFLAT_EARLY: &[Track] = &[TRACK_PLAYING_WITH_DANGER, TRACK_CP_VIOLATION];
const FUNCFLAT_MID: &[Track] = &[TRACK_ROBOTS, TRACK_VORTAL_COMBAT];
const FUNCFLAT_LATE: &[Track] = &[TRACK_MEDIC, TRACK_ADRENALINE_GUITAR];

const CARCON_EARLY: &[Track] = &[TRACK_MUTE_CITY, TRACK_LIGHTS_CAMERA_ACTION];
const CARCON_MID: &[Track] = &[TRACK_ROOFTOP_RUN, TRACK_CONCEPT_OF_LOVE];
const CARCON_LATE: &[Track] = &[TRACK_BIG_BLUE, TRACK_HOT_PURSUIT];

const BALBOA_EARLY: &[Track] = &[TRACK_DAYS_MOTHER_WAS_THERE, TRACK_RESTORING_THE_LIGHT];
const BALBOA_MID: &[Track] = &[TRACK_GERUDO_VALLEY, TRACK_THE_OPENED_WAY];
const BALBOA_LATE: &[Track] = &[TRACK_RIVERS_IN_THE_DESERT, TRACK_THE_AIRBUSTER];

const HALLOW_EARLY: &[Track] = &[TRACK_YOUR_CONTRACT_EXPIRED, TRACK_DRACULAS_CASTLE];
const HALLOW_MID: &[Track] = &[TRACK_THE_GRIMM_TROUPE, TRACK_CLOCK_TOWER];
const HALLOW_LATE: &[Track] = &[TRACK_NIGHTMARE_KING, TRACK_BLOODY_TEARS];

const MINES_EARLY: &[Track] = &[TRACK_RESURRECTIONS, TRACK_MAGMOOR_CAVERNS];
const MINES_MID: &[Track] = &[TRACK_ANTARCTIC_OSCILLATION, TRACK_ABANDON_SHIP];
const MINES_LATE: &[Track] = &[TRACK_DANCE_OF_DREADNOUGHT, TRACK_TURBO_KILLER];

const ELYSIA_EARLY: &[Track] = &[TRACK_THE_EXALTED_EARLY, TRACK_HYRULE_CASTLE];
const ELYSIA_MID: &[Track] = &[TRACK_THE_KING_AND_THE_BULL, TRACK_THE_EXALTED_COMBAT];
const ELYSIA_LATE: &[Track] = &[TRACK_THE_UNSEEN_ONES, TRACK_DECISIVE_BATTLE_II];

const HEVEN_EARLY: &[Track] = &[TRACK_RAIN_FORMERLY_PURPLE, TRACK_RESTORING_THE_LIGHT];
const HEVEN_MID: &[Track] = &[TRACK_YOU_WILL_KNOW_OUR_NAMES, TRACK_REACH_FOR_THE_SUMMIT];
const HEVEN_LATE: &[Track] = &[STAGE_LATE[1], TRACK_DECISIVE_BATTLE_II];

const CALAMITY_EARLY: &[Track] = &[TRACK_DRACULAS_CASTLE, TRACK_THE_TRAGIC_PRINCE];
const CALAMITY_MID: &[Track] = &[TRACK_CLOCK_TOWER, STAGE_MIDDLE[0]];
const CALAMITY_LATE: &[Track] = &[TRACK_BLOODY_TEARS, TRACK_RAGE_AWAKENED];

const CALAMITY2_EARLY: &[Track] = &[TRACK_THE_TRAGIC_PRINCE, TRACK_DRACULAS_CASTLE];
const CALAMITY2_MID: &[Track] = &[TRACK_THE_13TH_STRUGGLE, TRACK_CLOCK_TOWER];
const CALAMITY2_LATE: &[Track] = &[TRACK_RAGE_AWAKENED, TRACK_BLOODY_TEARS];

const ALTAR_EARLY: &[Track] = &[TRACK_HYRULE_CASTLE, TRACK_RESTORING_THE_LIGHT];
const ALTAR_MID: &[Track] = &[TRACK_THE_OPENED_WAY, TRACK_THROUGH_ASPHODEL];
const ALTAR_LATE: &[Track] = &[TRACK_THE_AIRBUSTER, TRACK_RIVERS_IN_THE_DESERT];

const GROUNDZERO_EARLY: &[Track] = &[TRACK_MAGMOOR_CAVERNS, TRACK_THROUGH_ASPHODEL];
const GROUNDZERO_MID: &[Track] = &[TRACK_BFG_DIVISION, TRACK_DANCE_OF_DREADNOUGHT];
const GROUNDZERO_LATE: &[Track] = &[TRACK_ONLY_THING_THEY_FEAR, TRACK_THE_UNSEEN_ONES];

const MOTHERSHIP_EARLY: &[Track] = &[TRACK_SUICIDE_MISSION, TRACK_HYDROGEN];
const MOTHERSHIP_MID: &[Track] = &[TRACK_ABANDON_SHIP, TRACK_MAKE_THIS_RIGHT];
const MOTHERSHIP_LATE: &[Track] = &[TRACK_MJOLNIR_MIX, TRACK_TURBO_KILLER];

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
