use super::hit::TooltipContext;
use super::layout::*;
use super::theme::*;
use super::*;
use crate::discord::Link;
use crate::game::state::GameState;
use crate::hud::flags::{Flag, Flags};
use crate::hud::timeline::{self, Filter};
use crate::relay::party::PartyRow;
use crate::relay::proto::{MAX_DAMAGE, MAX_MEMBERS};
use crate::update::Badge;
use crate::vr::VrStatus;

mod details;
mod hits;
mod music_strip_shots;
mod pages;
mod png_writer;
mod responsive;
mod settings_shots;
mod smoke;
mod smoke_checks;

pub(super) use png_writer::{crc32, png};

pub(super) fn frame() -> Frame {
    Frame {
        now: 0,
        environment: Environment::InWorld,
        pages: 1,
        view_page: 0,
        flags: Flags::default()
            .with(Flag::LogOk, true)
            .with(Flag::Topmost, true)
            .with(Flag::Sound, true),
        scale: 1.0,
        scale_max: MAX_SCALE,
        alpha: 100,
        sound_volume: 100,
        music_volume: 25,
        window: 10,
        flash_progress: 1.0,
        taken_flash_progress: 1.0,
        warning_progress: 1.0,
        dead_pulse: 0.0,
        hover: Some(Hit::Close),
        pressed: None,
        tip: None,
        vr: VrStatus::Off,
        progress_shown: 0.5,
        dps_shown: 0.0,
        fight_dps_shown: 0.0,
        taken_shown: 0.0,
        taken_rate_shown: 0.0,
        update: Badge::None,
        discord: Link::Off,
        board_status: 0,
        board_delete: 0,
        view_run: Some(0),
        view_group: Some(0),
        group_pages: 1,
        split_top: 0,
        sync: RunSync::Idle,
        music_track: None,
        music_cache_bytes: 0,
        vr_config: crate::vr::VrConfig::default(),
        fight_strike: 0,
        fight_non_strike: 0,
    }
}

pub(super) fn pixel_at(renderer: &Renderer, pixel_x: i32, pixel_y: i32) -> u32 {
    renderer.pixel_at(pixel_x, pixel_y)
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub(super) fn from_bounding(rect: pageframe_dom::BoundingRect) -> Self {
        let left = crate::numeric::to_f32(rect.x);
        let top = crate::numeric::to_f32(rect.y);
        let width = crate::numeric::to_f32(rect.width);
        let height = crate::numeric::to_f32(rect.height);
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    pub(super) fn width(self) -> f32 {
        self.right - self.left
    }

    pub(super) fn height(self) -> f32 {
        self.bottom - self.top
    }

    pub(super) fn overlaps(self, other: Self) -> bool {
        self.left < other.right - 0.5
            && other.left < self.right - 0.5
            && self.top < other.bottom - 0.5
            && other.top < self.bottom - 0.5
    }

    pub(super) fn inside(self, container: Self) -> bool {
        self.left >= container.left - 0.5
            && self.top >= container.top - 0.5
            && self.right <= container.right + 0.5
            && self.bottom <= container.bottom + 0.5
    }
}

pub(super) fn viewport_rect(renderer: &Renderer) -> RectF {
    RectF {
        left: 0.0,
        top: 0.0,
        right: crate::numeric::to_f32(renderer.logical_width()),
        bottom: crate::numeric::to_f32(renderer.logical_height()),
    }
}

pub(super) fn selector_rect(renderer: &Renderer, selector: &str) -> Option<RectF> {
    let doc = renderer.doc();
    let node_id = doc.query_selector(selector).unwrap()?;
    let rect = doc.get_client_bounding_rect(node_id)?;
    Some(RectF::from_bounding(rect))
}

pub(super) fn id_rect(renderer: &Renderer, element_id: &str) -> Option<RectF> {
    let doc = renderer.doc();
    let node_id = doc.get_element_by_id(element_id)?;
    let rect = doc.get_client_bounding_rect(node_id)?;
    Some(RectF::from_bounding(rect))
}

pub(super) fn has_visible_box(renderer: &Renderer, element_id: &str) -> bool {
    id_rect(renderer, element_id).is_some_and(|rect| rect.width() > 0.5 && rect.height() > 0.5)
}

fn is_settings_hit(hit: Hit) -> bool {
    matches!(
        hit,
        Hit::ScaleDown
            | Hit::ScaleUp
            | Hit::AlphaDown
            | Hit::AlphaUp
            | Hit::WindowDown
            | Hit::WindowUp
            | Hit::Sound
            | Hit::SoundVolume
            | Hit::Music
            | Hit::MusicVolume
            | Hit::MusicCacheClear
            | Hit::VrHand
            | Hit::VrPlace
            | Hit::Discord
            | Hit::Usage
            | Hit::Board
            | Hit::BoardDelete
    )
}

fn smoke_game_state() -> GameState {
    const LINE_PREFIX: &str = "2026.09.07 09:12:28 Debug      -  ";
    let mut game_state = GameState::default();
    game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now in stage: Stage_Test on phase: 0.5 as class: Blade"
    ));
    game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.5"
    ));
    game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: KakarotPhase2(Clone) on phase: 0.5"
    ));
    game_state.feed(&format!(
        "{LINE_PREFIX}damage has been taken: 12, from source: (Kakarot) attack_Kick"
    ));
    game_state.feed(&format!(
        "{LINE_PREFIX}damage has been taken: 3, from source: "
    ));
    game_state.feed(&format!(
        "{LINE_PREFIX}Local controller dead, switching off."
    ));
    game_state
}

fn tip_context() -> TooltipContext {
    TooltipContext {
        flags: Flags::default()
            .with(Flag::Live, true)
            .with(Flag::LogOpen, true),
        board_status: 0,
        board_delete: 0,
        music_track: None,
        music_cache_bytes: 0,
    }
}

fn fight_log(secs: u64, is_me_targeted: bool) -> (GameState, u64) {
    let line = |seconds: u64, message: &str| {
        format!(
            "2026.09.07 {:02}:{:02}:{:02} Debug      -  {message}",
            9 + seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    };
    let mut game_state = GameState::default();
    game_state.feed(&line(0, "User Authenticated: Me (Alt) (usr_1)"));
    game_state.feed(&line(
        0,
        "ECLIPTICA - now in stage: Stage_Test on phase: 0.5 as class: Blade",
    ));
    game_state.feed(&line(
        1,
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.5",
    ));
    for seconds in 2..secs {
        game_state.feed(&line(
            seconds,
            &format!("Dealing {} STRIKE damage", seconds * 10),
        ));
    }
    let who = if is_me_targeted {
        "Me (Alt)"
    } else {
        "Someone"
    };
    game_state.feed(&line(
        secs,
        &format!("ownership of Kakarot transferred to {who}"),
    ));
    let now = crate::game::event::split_line(&line(secs, "x"))
        .unwrap()
        .timestamp;
    (game_state, now)
}

fn prompt_frame(update: Badge) -> Frame {
    Frame {
        update,
        flags: frame().flags.with(Flag::PromptOpen, true),
        hover: None,
        ..frame()
    }
}

fn main_frame() -> Frame {
    Frame {
        view_run: None,
        view_group: None,
        ..frame()
    }
}

pub(super) fn party_row(
    name: &str,
    is_you: bool,
    damage: u64,
    taken: u64,
    share: Option<u32>,
    dps: u64,
) -> PartyRow {
    PartyRow {
        name: name.to_string(),
        is_local_player: is_you,
        is_live: true,
        damage,
        taken,
        life: 0,
        share,
        dps,
        ..Default::default()
    }
}

pub(super) fn log_view(filter: Filter) -> LogView {
    LogView {
        scroll: 0.0,
        filter,
        hover: None,
        is_dragging: false,
        thumb_progress: 0.0,
        slide: 0.0,
        tip: None,
        thumb: None,
    }
}

pub(super) fn pane(rows: Vec<PartyRow>) -> PartyPane {
    PartyPane {
        is_enabled: true,
        is_ready: true,
        link: crate::relay::Link::Connected,
        present_count: rows.len() + 2,
        fight: Some(PartyFight {
            name: "Ha'kli".to_string(),
            secs: 83,
            is_live: true,
            is_down: false,
            ..PartyFight::default()
        }),
        rows,
        ..PartyPane::default()
    }
}

pub(super) fn sample_party() -> Vec<PartyRow> {
    vec![
        party_row(
            "Be\u{430}r (Hands)",
            false,
            1_284_310,
            4_120,
            Some(41),
            18_420,
        ),
        party_row("Me (Alt)", true, 902_115, 18_904, Some(29), 12_007),
        party_row("Mira", false, 610_002, 655, Some(19), 9_880),
        PartyRow {
            is_live: false,
            ..party_row(
                "\u{6c17}\u{307e}\u{3050}\u{308c} Sora",
                false,
                230_440,
                31_377,
                Some(7),
                3_120,
            )
        },
        party_row("Tobias_77", false, 118_900, 0, Some(4), 2_500),
    ]
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Stress {
    Short,
    Names,
    Huge,
}

pub(super) fn stress_party(stress: Stress) -> Vec<PartyRow> {
    let scripts = ["W", "\u{6c17}", "\u{430}", "\u{1d04}", "m", "\u{5d0}"];
    (0..MAX_MEMBERS)
        .map(|index| {
            let name = if stress == Stress::Short {
                format!("P{index}")
            } else {
                scripts[index % scripts.len()].repeat(400)
            };
            let (damage, dps) = if stress == Stress::Huge {
                (
                    MAX_DAMAGE - crate::numeric::to_u64(index),
                    u64::MAX - crate::numeric::to_u64(index),
                )
            } else {
                (5_000 - crate::numeric::to_u64(index), 120)
            };
            PartyRow {
                is_live: index % 5 != 4,
                ..party_row(&name, index == 3, damage, damage, Some(100), dps)
            }
        })
        .collect()
}

struct Sheet {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

impl Sheet {
    fn new(width: u32, height: u32) -> Self {
        let mut rgb = Vec::with_capacity(crate::numeric::to_usize(width * height * 3));
        for _ in 0..width * height {
            rgb.extend_from_slice(&[0x0b, 0x0b, 0x10]);
        }
        Sheet { width, height, rgb }
    }

    fn put(
        &mut self,
        renderer: &Renderer,
        origin_x: u32,
        origin_y: u32,
        clip: (i32, i32, i32, i32),
    ) {
        let (clip_x, clip_y, clip_width, clip_height) = (
            renderer.device_pixels(clip.0),
            renderer.device_pixels(clip.1),
            renderer.device_pixels(clip.2),
            renderer.device_pixels(clip.3),
        );
        for pixel_y in 0..clip_height {
            for pixel_x in 0..clip_width {
                let color = pixel_at(renderer, clip_x + pixel_x, clip_y + pixel_y);
                let index = crate::numeric::to_usize(
                    ((origin_y + pixel_y.cast_unsigned()) * self.width
                        + origin_x
                        + pixel_x.cast_unsigned())
                        * 3,
                );
                self.rgb[index] = crate::numeric::to_u8(color & 0xff);
                self.rgb[index + 1] = crate::numeric::to_u8((color >> 8) & 0xff);
                self.rgb[index + 2] = crate::numeric::to_u8((color >> 16) & 0xff);
            }
        }
    }

    fn save(&self, name: &str) {
        let directory = debug_sheets_directory();
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            directory.join(name),
            png(self.width, self.height, &self.rgb),
        )
        .unwrap();
    }
}

fn debug_sheets_directory() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("debug-sheets")
}

fn boss_fight(boss: &str) -> (GameState, u64) {
    let line = |seconds: u64, message: &str| {
        format!("2026.09.07 09:00:{seconds:02} Debug      -  {message}")
    };
    let mut game_state = GameState::default();
    game_state.feed(&line(0, "User Authenticated: Me (Alt) (usr_1)"));
    game_state.feed(&line(
        0,
        "ECLIPTICA - now in stage: Stage_Test on phase: 0.5 as class: Blade",
    ));
    game_state.feed(&line(
        1,
        &format!("ECLIPTICA - now fighting boss: {boss}(Clone) on phase: 0.5"),
    ));
    for seconds in 2..20 {
        game_state.feed(&line(seconds, "Dealing 50 STRIKE damage"));
    }
    game_state.feed(&line(
        20,
        &format!("ownership of {boss} transferred to Me (Alt)"),
    ));
    let now = crate::game::event::split_line(&line(20, "x"))
        .unwrap()
        .timestamp;
    (game_state, now)
}

const LONG_BOSSES: [&str; 4] = [
    "OnyxPilotOfTheVeryLongAndUnreasonablyNamedEclipseVanguard",
    "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW",
    "Mk2GolemMk2GolemMk2GolemMk2GolemMk2GolemMk2GolemMk2GolemMk2Golem",
    "東京BossÉclairBêteΩmegaLord東京BossÉclairBêteΩmegaLord東京Boss",
];

fn caught_up() -> GameState {
    let (peer, mut game_state) = late_party();
    assert_eq!(game_state.catch_up(&peer.summary().unwrap()), Some(true));
    game_state
}

fn late_party() -> (GameState, GameState) {
    let line = |game_state: &mut GameState, time: &str, message: &str| {
        game_state.feed(&format!("2026.10.26 {time} Debug      -  {message}"));
    };
    let mut peer = GameState::default();
    for (time, message) in [
        (
            "15:40:00",
            "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
        ),
        ("15:41:00", "Dealing 4000 STRIKE damage"),
        (
            "15:44:00",
            "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
        ),
        ("15:45:00", "Dealing 9000 STRIKE damage"),
        ("15:47:30", "Boss Nan dead, personal damage dealt: "),
        ("15:47:30", "STRIKE DMG: 9000"),
        ("15:47:30", "NON-STRIKE DMG: 0"),
        ("15:47:40", "ECLIPTICA - now in intermission"),
        (
            "15:52:00",
            "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.1 as class: Spellhammer",
        ),
        (
            "16:01:00",
            "ECLIPTICA - now fighting boss: HaKli(Clone) on phase: 0",
        ),
    ] {
        line(&mut peer, time, message);
    }
    let mut game_state = GameState::default();
    line(
        &mut game_state,
        "16:01:04",
        "ECLIPTICA - now fighting boss: HaKli(Clone) on phase: 0",
    );
    for second in 5..60 {
        line(
            &mut game_state,
            &format!("16:01:{second:02}"),
            "Dealing 700 STRIKE damage",
        );
    }
    line(
        &mut game_state,
        "16:02:00",
        "Dealing 300 damage to you from HaKli Slam",
    );
    (peer, game_state)
}

fn missed_frames(game_state: &GameState) -> [Frame; 2] {
    let now = crate::game::event::split_line("2026.10.26 16:02:00 Debug      -  x")
        .unwrap()
        .timestamp;
    let pages = game_state.runs[0].pages().len();
    [
        Frame {
            now,
            flags: frame()
                .flags
                .with(Flag::RunSelected, true)
                .with(Flag::GroupSelected, true),
            view_run: Some(0),
            view_group: Some(0),
            group_pages: pages,
            pages: 1,
            ..frame()
        },
        Frame {
            now,
            flags: frame()
                .flags
                .with(Flag::StagesButton, true)
                .with(Flag::Stages, true),
            ..frame()
        },
    ]
}

fn sync_frames() -> [(&'static str, GameState, RunSync); 3] {
    let (_, waiting) = late_party();
    [
        ("joined late, syncing", waiting, RunSync::Waiting),
        ("synced", caught_up(), RunSync::Done),
        ("synced, later", caught_up(), RunSync::Idle),
    ]
}

fn sync_now() -> u64 {
    crate::game::event::split_line("2026.10.26 16:02:00 Debug      -  x")
        .unwrap()
        .timestamp
}
