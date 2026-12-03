use super::super::Renderer;
use super::super::format::{
    format_ago, format_animated, format_duration, format_run_deaths, group_digits,
};
use super::super::frame::Frame;
use super::super::layout::{
    CONTENT_WIDTH, GRAPH_BOUNDS, GRAPH_OFFSET_Y, MARGIN, TAKEN_CARD_HEIGHT, TAKEN_CARD_TOP,
};
use super::super::theme::{
    AMBER, CARD, DANGER, DIM, FONT_BODY, FONT_TINY, TEXT, ease_out_cubic, mix,
};
use super::{
    DASH, Live, LiveTaken, MISSED_FROM, average_hit, format_deaths, live_kind, or_dash, or_none,
};
use crate::game::names::boss_name;
use crate::game::run::{FightGroup, merge_tallies};
use crate::game::source::describe_source;
use crate::game::state::GameState;
use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, DT_RIGHT, DT_VCENTER};

impl Renderer {
    pub(super) fn draw_dealt_card(
        &self,
        frame: &Frame,
        game_state: &GameState,
        history: Option<&FightGroup>,
    ) {
        let now = frame.now;
        self.fill_rounded(MARGIN, 186, CONTENT_WIDTH, 92 + GRAPH_OFFSET_Y, 8, CARD);
        self.card_graph(frame, game_state, history, GRAPH_BOUNDS.1, false);
        let line_y = 288;
        if frame.is_live() {
            self.dealt_live(frame, game_state, line_y);
        } else if let Some(group) = history.filter(|group| group.is_missed) {
            self.statistic(192, 0, "DMG", DASH, DIM);
            self.statistic(192, 1, "DPS", DASH, DIM);
            self.statistic(192, 2, "TIME", &format_duration(group.duration(now)), AMBER);
            self.text(
                (MARGIN + 12, line_y, CONTENT_WIDTH - 24),
                FONT_BODY,
                DIM,
                DT_LEFT,
                MISSED_FROM,
            );
        } else if let Some(group) = history {
            let duration = group.duration(now);
            self.statistic(192, 0, "DMG", &group_digits(group.damage), AMBER);
            self.statistic(192, 1, "DPS", &group.dps(now).to_string(), AMBER);
            self.statistic(192, 2, "TIME", &format_duration(duration), AMBER);
            match group.kill {
                Some((strike, other)) => {
                    let line = format!(
                        "{}  {} strike + {} other",
                        if group.last.is_lost { "dealt" } else { "kill" },
                        group_digits(strike),
                        group_digits(other)
                    );
                    self.text(
                        (MARGIN + 12, line_y, CONTENT_WIDTH - 24),
                        FONT_BODY,
                        TEXT,
                        DT_LEFT,
                        &line,
                    );
                }
                None => {
                    self.text(
                        (MARGIN + 12, line_y, CONTENT_WIDTH - 24),
                        FONT_BODY,
                        DIM,
                        DT_LEFT,
                        if group.is_stage() {
                            "clearing before the boss"
                        } else {
                            "no kill recorded"
                        },
                    );
                }
            }
        } else if let Some(run) = frame.view_run.map(|index| &game_state.runs[index]) {
            let active = run.active_secs(run.end_timestamp.unwrap_or(now));
            self.statistic(192, 0, "DMG", &group_digits(run.damage()), AMBER);
            self.statistic(
                192,
                1,
                "DPS",
                &(run.damage() / active.max(1)).to_string(),
                AMBER,
            );
            self.statistic(192, 2, "CLEARING", &format_duration(active), AMBER);
            self.text(
                (MARGIN + 12, line_y, CONTENT_WIDTH - 24),
                FONT_BODY,
                DIM,
                DT_LEFT,
                "no boss fight",
            );
        } else {
            self.text(
                (MARGIN + 12, 208, CONTENT_WIDTH - 24),
                FONT_BODY,
                DIM,
                DT_LEFT,
                "no data",
            );
        }
    }

    fn draw_live_taken(&self, frame: &Frame, game_state: &GameState, history: Option<&FightGroup>) {
        let now = frame.now;
        let top = TAKEN_CARD_TOP;
        let stat_y = top + 6;
        let line_y = top + 102;
        let small_y = top + 128;
        let list_y = top + 170;
        let taken = LiveTaken::of(frame, game_state);
        self.statistic(stat_y, 0, &taken.first_label, &taken.first_value, DANGER);
        self.statistic(stat_y, 1, taken.second_label, &taken.second_value, DANGER);
        self.statistic(stat_y, 2, taken.third_label, &taken.third_value, DANGER);
        self.card_graph(frame, game_state, history, top + 54, true);
        match game_state.taken.back().filter(|_| !frame.is_empty()) {
            Some(last) => {
                let (who, attack) = describe_source(&last.source);
                let line = format!("last hit  {}   {who}   {attack}", last.amount);
                self.text_in_bounds(
                    (MARGIN + 12, line_y, CONTENT_WIDTH - 80, 18),
                    FONT_BODY,
                    TEXT,
                    DT_LEFT | DT_VCENTER,
                    &line,
                );
                self.text_in_bounds(
                    (MARGIN + 12, line_y, CONTENT_WIDTH - 24, 18),
                    FONT_TINY,
                    DIM,
                    DT_RIGHT | DT_VCENTER,
                    &format_ago(now, last.timestamp),
                );
            }
            None => self.text(
                (MARGIN + 12, line_y, CONTENT_WIDTH - 24),
                FONT_BODY,
                DIM,
                DT_LEFT,
                "no hits yet",
            ),
        }
        self.small_statistic(small_y, 0, "HITS", &taken.hits);
        self.small_statistic(small_y, 1, "BIGGEST HIT", &taken.big);
        self.small_statistic(small_y, 2, "AVG HIT", &taken.average);
        let deaths = game_state.live_run().map_or(0, |run| run.deaths);
        let note = (!frame.is_empty() && deaths > 0).then(|| format_run_deaths(deaths));
        self.breakdown(list_y, &taken.attacks, note.as_deref(), taken.empty);
    }

    fn dealt_live(&self, frame: &Frame, game_state: &GameState, line_y: i32) {
        let now = frame.now;
        let kind = live_kind(frame, game_state);
        let window = format!("DPS {}s", frame.window);
        let (first_label, first_value, second_label, second_value, third_label, third_value) =
            match kind {
                Live::PreBoss => (
                    window.as_str(),
                    or_dash(frame, format_animated(frame.dps_shown)),
                    "STAGE DPS",
                    group_digits(game_state.stage_dps(now)),
                    "STAGE DMG",
                    group_digits(game_state.stage_stats.damage),
                ),
                Live::Inter(run) => {
                    let active = run.active_secs(now).max(1);
                    (
                        "RUN DPS",
                        group_digits(run.damage() / active),
                        "RUN DMG",
                        group_digits(run.damage()),
                        "BOSSES",
                        format!("{}/{}", run.kills(), run.fights.len()),
                    )
                }
                Live::Fight => (
                    window.as_str(),
                    format_animated(frame.dps_shown),
                    "FIGHT DPS",
                    format_animated(frame.fight_dps_shown),
                    "FIGHT DMG",
                    group_digits(game_state.fight_damage),
                ),
                Live::Idle => (
                    window.as_str(),
                    or_dash(frame, format_animated(frame.dps_shown)),
                    "FIGHT DPS",
                    DASH.to_string(),
                    "FIGHT DMG",
                    DASH.to_string(),
                ),
            };
        self.statistic(192, 0, first_label, &first_value, AMBER);
        self.statistic(192, 1, second_label, &second_value, AMBER);
        self.statistic(192, 2, third_label, &third_value, AMBER);
        match game_state.last_kill_total().filter(|_| !frame.is_empty()) {
            Some((boss, strike, other)) => {
                let line = format!(
                    "last kill  {}   {} strike + {} other",
                    boss_name(&boss),
                    group_digits(strike),
                    group_digits(other)
                );
                self.text(
                    (MARGIN + 12, line_y, CONTENT_WIDTH - 24),
                    FONT_BODY,
                    TEXT,
                    DT_LEFT,
                    &line,
                );
            }
            None => self.text(
                (MARGIN + 12, line_y, CONTENT_WIDTH - 24),
                FONT_BODY,
                DIM,
                DT_LEFT,
                "no kills yet",
            ),
        }
    }

    pub(super) fn draw_taken_card(
        &self,
        frame: &Frame,
        game_state: &GameState,
        history: Option<&FightGroup>,
    ) {
        let now = frame.now;
        let card = mix(
            CARD,
            DANGER,
            0.22 * (1.0 - ease_out_cubic(frame.taken_flash_progress)),
        );
        let top = TAKEN_CARD_TOP;
        self.fill_rounded(MARGIN, top, CONTENT_WIDTH, TAKEN_CARD_HEIGHT, 8, card);
        let stat_y = top + 6;
        let line_y = top + 102;
        let small_y = top + 128;
        let list_y = top + 170;
        if frame.is_live() {
            self.draw_live_taken(frame, game_state, history);
        } else if history.is_some_and(|group| group.is_missed) {
            self.statistic(stat_y, 0, "TAKEN", DASH, DIM);
            self.statistic(stat_y, 1, "DTPS", DASH, DIM);
            self.statistic(stat_y, 2, "HITS", DASH, DIM);
            self.card_graph(frame, game_state, history, top + 54, true);
            self.small_statistic(small_y, 0, "BIGGEST HIT", DASH);
            self.small_statistic(small_y, 1, "AVG HIT", DASH);
            self.breakdown(list_y, &[], None, DASH);
        } else if let Some(group) = history {
            let duration = group.duration(now).max(1);
            self.statistic(stat_y, 0, "TAKEN", &group_digits(group.taken), DANGER);
            self.statistic(
                stat_y,
                1,
                "DTPS",
                &(group.taken / duration).to_string(),
                DANGER,
            );
            self.statistic(stat_y, 2, "HITS", &group.hits.to_string(), DANGER);
            self.card_graph(frame, game_state, history, top + 54, true);
            let deaths: u32 = group.fights.iter().map(|fight| fight.deaths).sum();
            self.deaths_line(line_y, deaths);
            let big = group
                .fights
                .iter()
                .map(|fight| fight.max_hit)
                .max()
                .unwrap_or(0);
            self.small_statistic(small_y, 0, "BIGGEST HIT", &or_none(big));
            self.small_statistic(small_y, 1, "AVG HIT", &average_hit(group.taken, group.hits));
            let attacks = merge_tallies(group.fights.iter().map(|fight| fight.attacks.as_slice()));
            self.breakdown(list_y, &attacks, None, "nothing hit you");
        } else if let Some(run) = frame.view_run.map(|index| &game_state.runs[index]) {
            let active = run.active_secs(run.end_timestamp.unwrap_or(now)).max(1);
            self.statistic(stat_y, 0, "TAKEN", &group_digits(run.taken()), DANGER);
            self.statistic(
                stat_y,
                1,
                "DTPS",
                &(run.taken() / active).to_string(),
                DANGER,
            );
            self.statistic(stat_y, 2, "HITS", &run.hit_count().to_string(), DANGER);
            self.deaths_line(line_y, run.deaths);
            self.small_statistic(small_y, 0, "BIGGEST HIT", &or_none(run.max_hit()));
            self.small_statistic(
                small_y,
                1,
                "AVG HIT",
                &average_hit(run.taken(), run.hit_count()),
            );
            self.breakdown(list_y, &run.attacks(), None, "nothing hit you");
        } else {
            self.text(
                (MARGIN + 12, stat_y + 16, CONTENT_WIDTH - 24),
                FONT_BODY,
                DIM,
                DT_LEFT,
                "no data",
            );
        }
    }

    fn deaths_line(&self, top: i32, deaths: u32) {
        match deaths {
            0 => self.text(
                (MARGIN + 12, top, CONTENT_WIDTH - 24),
                FONT_BODY,
                DIM,
                DT_LEFT,
                "no deaths",
            ),
            count => self.text(
                (MARGIN + 12, top, CONTENT_WIDTH - 24),
                FONT_BODY,
                TEXT,
                DT_LEFT,
                &format_deaths(count),
            ),
        }
    }
}
