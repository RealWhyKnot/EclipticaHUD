use super::Track;

pub(crate) const LOBBY: Track = Track::looped("C6Ir95oKIzg", 22_610, 12_910, 314_920);

pub(crate) const INTERMISSION: &[Track] = &[
    Track::looped("so2jp2gtVnk", 0, 0, 196_400),
    Track::looped("M3S5hhvpDDg", 0, 0, 230_800),
    Track::looped("0-jvmh_lMXI", 17_360, 17_360, 314_400),
    Track::looped("fOzvP1I5tLU", 10_400, 10_400, 415_600),
];

pub(crate) const STAGE_EARLY: &[Track] = &[
    Track::looped("dSpYUpBYhwA", 20, 20, 211_200),
    Track::looped("VOvAN-b2nJI", 4_230, 12_300, 193_000),
    Track::looped("v3a2d4LxeVY", 11_830, 0, 244_000),
    Track::looped("aNq4t6ECNW4", 7_870, 0, 209_000),
    Track::looped("Okh-AFhiMaY", 134_100, 131_920, 402_600),
];

pub(crate) const STAGE_EARLY_EXTRA: &[Track] = &[
    Track::looped("aGb-6wwDrpc", 250, 250, 297_000),
    Track::looped("8FlsEBR6GD8", 300, 300, 454_400),
    Track::looped("iyX_qouAmfE", 1_050, 1_050, 274_000),
    Track::looped("HaMBmBeNvtM", 2_800, 2_800, 344_600),
    Track::looped("N8OHSXvneOE", 150, 150, 217_600),
    Track::looped("WhnuFB6Pg54", 400, 400, 294_000),
];

pub(crate) const STAGE_EARLY_MORE: &[Track] = &[
    STAGE_EARLY[0],
    STAGE_EARLY[1],
    STAGE_EARLY[2],
    STAGE_EARLY[3],
    STAGE_EARLY[4],
    STAGE_EARLY_EXTRA[0],
    STAGE_EARLY_EXTRA[1],
    STAGE_EARLY_EXTRA[2],
    STAGE_EARLY_EXTRA[3],
    STAGE_EARLY_EXTRA[4],
    STAGE_EARLY_EXTRA[5],
];

pub(crate) const STAGE_MIDDLE: &[Track] = &[
    Track::looped("s_n5FREXbhc", 3_390, 3_390, 179_400),
    Track::looped("lvPTvb5yKeo", 18_800, 16_520, 199_600),
    Track::looped("0OAPf23pw8g", 1_600, 180, 228_000),
    Track::looped("zW3pe375HR0", 9_760, 9_760, 425_400),
    Track::looped("wPbiCNlBVZ0", 640, 640, 310_800),
];

pub(crate) const STAGE_MIDDLE_EXTRA: &[Track] = &[
    Track::looped("EGXPAoyP_cg", 250, 250, 470_000),
    Track::looped("KEqMGuTOB5Q", 150, 150, 344_200),
    Track::looped("CzTCqW89Pxs", 600, 600, 318_400),
    Track::looped("AX9pqyjYZBM", 0, 0, 336_400),
    Track::looped("Rv_a6rlRjZk", 900, 900, 301_500),
    Track::looped("wanAbsG1o0I", 800, 800, 415_000),
];

pub(crate) const STAGE_MIDDLE_MORE: &[Track] = &[
    STAGE_MIDDLE[0],
    STAGE_MIDDLE[1],
    STAGE_MIDDLE[2],
    STAGE_MIDDLE[3],
    STAGE_MIDDLE[4],
    STAGE_MIDDLE_EXTRA[0],
    STAGE_MIDDLE_EXTRA[1],
    STAGE_MIDDLE_EXTRA[2],
    STAGE_MIDDLE_EXTRA[3],
    STAGE_MIDDLE_EXTRA[4],
    STAGE_MIDDLE_EXTRA[5],
];

pub(crate) const STAGE_LATE: &[Track] = &[
    Track::looped("n_Bcd9GL66s", 65_290, 65_290, 380_800),
    Track::looped("ysPtBjY8o_A", 2_180, 2_180, 323_600),
    Track::looped("DR9fDT0T_H8", 33_780, 33_780, 329_200),
    Track::looped("IYk5sZJxFtM", 880, 880, 381_000),
    Track::looped("AiHXaMT9x7s", 384_430, 377_480, 690_000),
];

pub(crate) const STAGE_LATE_EXTRA: &[Track] = &[
    Track::looped("Nn9trJXUrp0", 2_000, 2_000, 281_000),
    Track::looped("VTJcLE_VVX8", 1_500, 1_500, 270_000),
    Track::looped("m5ra-w1xct8", 0, 0, 334_800),
    Track::looped("OR6olLu61u8", 50, 50, 399_000),
    Track::looped("AjGb1w88Lr0", 50, 50, 213_800),
    Track::looped("36bUoh0HMIE", 0, 0, 216_800),
];

pub(crate) const STAGE_LATE_MORE: &[Track] = &[
    STAGE_LATE[0],
    STAGE_LATE[1],
    STAGE_LATE[2],
    STAGE_LATE[3],
    STAGE_LATE[4],
    STAGE_LATE_EXTRA[0],
    STAGE_LATE_EXTRA[1],
    STAGE_LATE_EXTRA[2],
    STAGE_LATE_EXTRA[3],
    STAGE_LATE_EXTRA[4],
    STAGE_LATE_EXTRA[5],
];

pub(crate) const BRINGER_DESERT: Track = Track::looped("yVXwqsJHHFA", 400, 48_000, 187_000);
pub(crate) const JIM_ENDING: Track = Track::one_shot("6lCwwTUl2d0", 406_590, 483_760);
pub(crate) const END_OF_TIME: Track = Track::looped("1Yl9jtK8fc4", 280, 280, 199_600);
pub(crate) const GILGAMESH_CLIMAX: Track =
    Track::looped("fmuyHQHXlxA", 14_000, 17_000, 288_800).with_entry(3_300, 1_000);

pub(super) fn non_boss_tracks() -> impl Iterator<Item = Track> {
    [LOBBY, BRINGER_DESERT, JIM_ENDING, END_OF_TIME]
        .into_iter()
        .chain(INTERMISSION.iter().copied())
        .chain(STAGE_EARLY.iter().copied())
        .chain(STAGE_EARLY_EXTRA.iter().copied())
        .chain(STAGE_MIDDLE.iter().copied())
        .chain(STAGE_MIDDLE_EXTRA.iter().copied())
        .chain(STAGE_LATE.iter().copied())
        .chain(STAGE_LATE_EXTRA.iter().copied())
}
