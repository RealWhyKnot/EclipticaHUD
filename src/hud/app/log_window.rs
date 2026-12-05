use super::App;
use super::animation::{SLIDE_MS, timed};
use crate::game::state::GameState;
use crate::hud::render::{Environment, LogHit, LogView, is_tip_ready};
use crate::hud::timeline::{self, Filter};
use std::time::Instant;

pub(super) const WHEEL_DELTA: i32 = 120;
const LOG_BODY_TOP: i32 = crate::hud::render::LOG_BODY.1;

impl App {
    fn log_source(&self) -> Option<timeline::Source<'_>> {
        Self::source(
            &self.game_state,
            self.selected_run,
            self.viewed_page(),
            self.environment(),
        )
    }

    fn source(
        game_state: &GameState,
        selected: Option<usize>,
        page: usize,
        environment: Environment,
    ) -> Option<timeline::Source<'_>> {
        match selected {
            None => timeline::live(game_state).filter(|_| environment == Environment::InWorld),
            Some(_) => game_state.runs.get(page).map(timeline::of_run),
        }
    }

    pub(super) fn log_reset(&mut self) {
        self.log.scroll = 0.0;
        self.log.scroll_shown = 0.0;
        self.log.rows = self.log_rows();
    }

    pub(crate) fn log_toggle(&mut self) {
        if self.log.is_visible {
            self.log_close();
        } else {
            self.log_open();
        }
    }

    pub(crate) fn log_open(&mut self) {
        self.log.is_visible = true;
        self.log.alpha = 0;
        self.log.alpha_shown = 0;
        self.log.opened_at = Some(Instant::now());
    }

    pub(crate) fn log_close(&mut self) {
        self.log.is_visible = false;
        self.log.drag = None;
        self.log.hover = None;
    }

    pub(crate) fn log_rows(&self) -> usize {
        timeline::timeline(self.log_source(), self.log.filter).len()
    }

    pub(crate) fn log_thumb(&self) -> Option<(i32, i32)> {
        timeline::thumb(
            self.log.rows,
            self.log.renderer.log_body_height(),
            self.log.scroll_shown,
        )
    }

    pub(crate) fn log_set_filter(&mut self, filter: Filter) {
        if self.log.filter != filter {
            self.log.filter = filter;
            self.log_reset();
        }
    }

    pub(super) fn log_clamp(&mut self) {
        let max = timeline::max_scroll(self.log.rows, self.log.renderer.log_body_height());
        self.log.scroll = self.log.scroll.clamp(0.0, max);
        self.log.scroll_shown = self.log.scroll_shown.clamp(0.0, max);
    }

    pub(crate) fn log_wheel(&mut self, delta: i32) {
        self.log.wheel_accumulator += delta;
        let steps = self.log.wheel_accumulator / WHEEL_DELTA;
        self.log.wheel_accumulator -= steps * WHEEL_DELTA;
        if steps != 0 {
            self.log.scroll -=
                crate::numeric::to_f32(steps) * 3.0 * crate::numeric::to_f32(timeline::ROW_HEIGHT);
            self.log_clamp();
            self.log.thumb_seen = Some(Instant::now());
        }
    }

    pub(crate) fn log_press(&mut self, hit: LogHit, top: i32) {
        match hit {
            LogHit::Title | LogHit::Count => {}
            LogHit::Close => self.log_close(),
            LogHit::Tab(filter) => self.log_set_filter(filter),
            LogHit::Thumb => self.log.drag = Some((top, self.log.scroll)),
            LogHit::Track => {
                let page = crate::numeric::to_f32(self.log.renderer.log_body_height());
                let is_above = self.log_thumb().is_some_and(|(row_top, _)| {
                    self.log.renderer.unscale(top) < LOG_BODY_TOP + row_top
                });
                self.log.scroll += if is_above { -page } else { page };
                self.log_clamp();
                self.log.thumb_seen = Some(Instant::now());
            }
        }
    }

    pub(crate) fn log_drag_to(&mut self, top: i32) {
        if let Some((start_y, start_scroll)) = self.log.drag {
            let offset_y = self.log.renderer.unscale(top - start_y);
            self.log.scroll = timeline::drag_scroll(
                self.log.rows,
                self.log.renderer.log_body_height(),
                start_scroll,
                offset_y,
            );
            self.log.scroll_shown = self.log.scroll;
            self.log.thumb_seen = Some(Instant::now());
        }
    }

    pub(crate) fn log_set_hover(&mut self, over: Option<LogHit>) -> bool {
        if over == self.log.hover {
            return false;
        }
        self.log.hover = over;
        self.log.hover_at = over.map(|_| Instant::now());
        true
    }

    pub(crate) fn log_tip(&self) -> Option<LogHit> {
        self.log.hover.filter(|_| is_tip_ready(self.log.hover_at))
    }

    pub(crate) fn log_release(&mut self) {
        self.log.drag = None;
    }

    pub(crate) fn render_log(&mut self) {
        let slide_progress = timed(self.log.slide_at, SLIDE_MS);
        let view = LogView {
            scroll: self.log.scroll_shown,
            filter: self.log.filter,
            hover: self.log.hover,
            tip: self.log_tip(),
            thumb: self.log_thumb(),
            is_dragging: self.log.drag.is_some(),
            thumb_progress: self.log.thumb_progress,
            slide: -(1.0 - crate::hud::render::ease_out_cubic(slide_progress))
                * crate::numeric::to_f32(timeline::ROW_HEIGHT),
        };
        let (selected, page, environment) =
            (self.selected_run, self.viewed_page(), self.environment());
        let source = Self::source(&self.game_state, selected, page, environment);
        self.log.renderer.draw_log(source, &view);
    }
}
