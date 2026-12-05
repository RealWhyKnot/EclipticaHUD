use super::App;
use crate::game::run::{Page, Run, Split};
use crate::hud::flags::Flag;
use crate::hud::render::{Environment, splits_visible_rows};

const SPLIT_STEP: i32 = 3;

impl App {
    pub(crate) fn pages(&self) -> usize {
        self.game_state.runs.len() + usize::from(self.game_state.live_run().is_none())
    }

    fn live_page(&self) -> usize {
        self.pages() - 1
    }

    pub(crate) fn viewed_page(&self) -> usize {
        self.selected_run
            .map_or(self.live_page(), |index| index.min(self.live_page()))
    }

    pub(crate) fn viewed_run(&self) -> Option<(usize, &Run)> {
        let page = self.viewed_page();
        self.game_state.runs.get(page).map(|run| (page, run))
    }

    pub(super) fn shown_run(&self) -> Option<(usize, &Run)> {
        if self.selected_run.is_none() && self.environment() != Environment::InWorld {
            return None;
        }
        self.viewed_run()
    }

    pub(crate) fn group_pages(&self) -> usize {
        let count = self.viewed_run().map_or(0, |(_, run)| run.pages().len());
        count + usize::from(self.selected_run.is_none() && self.game_state.boss.is_none())
    }

    fn live_group_index(&self) -> Option<usize> {
        self.group_pages().checked_sub(1)
    }

    pub(super) fn current_group(&self) -> Option<usize> {
        match self.viewed_group() {
            Some((index, _)) => Some(index),
            None => self.live_group_index(),
        }
    }

    pub(crate) fn viewed_group(&self) -> Option<(usize, Page)> {
        let (_, run) = self.viewed_run()?;
        let pages = run.pages();
        let last = pages.len().checked_sub(1)?;
        let index = match self.selected_group {
            Some(index) => index.min(last),
            None => self.live_group_index().filter(|index| *index <= last)?,
        };
        Some((index, pages[index].clone()))
    }

    pub(crate) fn is_live(&self) -> bool {
        self.selected_run.is_none() && self.selected_group.is_none()
    }

    pub(crate) fn run_previous(&mut self) -> bool {
        let page = self.viewed_page();
        if page == 0 {
            return false;
        }
        self.selected_run = Some(page - 1);
        self.selected_group = None;
        self.log_reset();
        self.split_top = 0;
        self.split_follow();
        true
    }

    pub(crate) fn run_next(&mut self) -> bool {
        match self.selected_run {
            Some(index) => {
                self.selected_run = (index + 1 < self.live_page()).then_some(index + 1);
                self.selected_group = None;
                self.log_reset();
                self.split_top = 0;
                self.split_follow();
                true
            }
            None => false,
        }
    }

    pub(crate) fn group_previous(&mut self) -> bool {
        match self.current_group() {
            Some(index) if index > 0 => {
                self.selected_group = Some(index - 1);
                self.split_follow();
                true
            }
            _ => false,
        }
    }

    pub(crate) fn group_next(&mut self) -> bool {
        match self.selected_group {
            Some(index) => {
                let live = self.live_group_index().unwrap_or(0);
                self.selected_group = (index + 1 < live).then_some(index + 1);
                self.split_follow();
                true
            }
            None => false,
        }
    }

    pub(crate) fn splits(&self) -> Vec<Split> {
        match self.shown_run() {
            Some((index, _)) => self.game_state.run_splits(index, self.now()),
            None => Vec::new(),
        }
    }

    fn split_current(&self) -> Option<usize> {
        if self.is_live() {
            return self.splits().len().checked_sub(1);
        }
        let (_, run) = self.shown_run()?;
        let (_, page) = self.viewed_group()?;
        Some(crate::numeric::to_usize(run.stage_of(&page)) - 1)
    }

    pub(crate) fn has_stages(&self) -> bool {
        (self.is_live() || self.viewed_group().is_some()) && !self.splits().is_empty()
    }

    pub(crate) fn should_show_stages(&self) -> bool {
        self.flags.has(Flag::Stages) && self.has_stages()
    }

    fn split_visible_rows(&self) -> usize {
        splits_visible_rows(self.main_size.1, self.flags.has(Flag::Music))
    }

    fn split_max(&self) -> usize {
        self.splits()
            .len()
            .saturating_sub(self.split_visible_rows())
    }

    pub(super) fn split_track(&mut self) {
        let seen = self
            .shown_run()
            .map(|(index, _)| index)
            .zip(self.split_current());
        if seen != self.split_seen {
            self.split_seen = seen;
            self.split_follow();
        }
    }

    pub(super) fn split_follow(&mut self) {
        let visible_rows = self.split_visible_rows();
        if let Some(current) = self.split_current() {
            if current < self.split_top {
                self.split_top = current;
            } else if current >= self.split_top + visible_rows {
                self.split_top = current.saturating_add(1).saturating_sub(visible_rows);
            }
        }
        self.split_top = self.split_top.min(self.split_max());
    }

    pub(crate) fn split_wheel(&mut self, delta: i32) -> bool {
        self.split_wheel_accumulator += delta;
        let steps = self.split_wheel_accumulator / super::log_window::WHEEL_DELTA;
        self.split_wheel_accumulator -= steps * super::log_window::WHEEL_DELTA;
        let top = crate::numeric::to_i32(self.split_top) - steps * SPLIT_STEP;
        let top = crate::numeric::to_usize(top.clamp(0, crate::numeric::to_i32(self.split_max())));
        let has_moved = top != self.split_top;
        self.split_top = top;
        has_moved
    }
}
