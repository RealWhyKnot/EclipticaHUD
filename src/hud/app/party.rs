#[path = "party_meta.rs"]
mod party_meta;

use super::App;
use super::animation::{COPIED_MS, FADE_MS, timed};
use crate::game::state::GameState;
use crate::history::{History, PartyRecord};
use crate::hud::flags::Flag;
use crate::hud::render::{
    DamageMode, Environment, PartyHit, PartyHitOptions, PartyPane, PartyView, RunSync,
    ease_out_cubic, is_tip_ready,
};
use crate::relay::party::{Party, PartyRow};
use crate::relay::proto::{Member, Room, Totals, member_hash, room_hash};
use crate::relay::{self, Link, PeerRun, Poll, Relay, Snapshot, Want};
use party_meta::{
    FightMeta, PeerSync, PostWipe, is_between_phases, is_meaningful_save, party_fight,
    record_to_pane, relay_totals,
};
use std::time::{Duration, Instant};

const POST_WIPE_MERGE_MS: u64 = 2_000;

pub(super) struct PartyState {
    table: Party,
    pane: PartyPane,
    live: PartyPane,
    epoch: Instant,
    session: u64,
    room: Option<String>,
    room_hash: Option<Room>,
    own_user_id: Option<String>,
    own: Option<Member>,
    fight: u64,
    progress: f32,
    meta: FightMeta,
    roster_sequence: Option<u64>,
    saved: Option<PartyRecord>,
    post_wipe: Option<PostWipe>,
    page: usize,
    pages: Option<usize>,
    mode: DamageMode,
    peer_sync: PeerSync,
    pub(super) relay: &'static dyn Relay,
}

impl PartyState {
    pub(super) fn new() -> Self {
        PartyState {
            table: Party::default(),
            pane: PartyPane::default(),
            live: PartyPane::default(),
            epoch: Instant::now(),
            session: 0,
            room: None,
            room_hash: None,
            own_user_id: None,
            own: None,
            fight: 0,
            progress: 0.0,
            meta: FightMeta::default(),
            roster_sequence: None,
            saved: None,
            post_wipe: None,
            page: 0,
            pages: None,
            mode: DamageMode::Total,
            peer_sync: PeerSync::default(),
            relay: &relay::HUB,
        }
    }

    #[cfg(test)]
    pub(super) fn pane(&self) -> &PartyPane {
        &self.pane
    }

    fn elapsed_millis(&self, at: Instant) -> u64 {
        crate::numeric::to_u64(at.saturating_duration_since(self.epoch).as_millis())
    }

    fn record(&self) -> Option<PartyRecord> {
        self.meta.to_record(&self.live, self.fight, self.progress)
    }

    fn close_fight(&mut self, game_state: &GameState) {
        if let Some(fight) = self.live.fight.as_mut() {
            self.meta.close(game_state, fight, self.fight);
        }
    }

    fn save(&mut self, database: Option<&mut History>) {
        if let Some(record) = self.record() {
            self.save_record(database, record);
        }
    }

    fn save_record(&mut self, database: Option<&mut History>, record: PartyRecord) {
        let Some(database) = database else {
            return;
        };
        if !is_meaningful_save(self.saved.as_ref(), &record) {
            return;
        }
        database.save_party(&record);
        self.saved = Some(record);
        self.pages = None;
    }

    fn table_rows(&self, now: u64, me: Option<&str>) -> Vec<PartyRow> {
        let mut rows = self.table.view(now);
        let me = me.unwrap_or("You");
        for row in rows
            .iter_mut()
            .filter(|candidate| candidate.is_local_player)
        {
            row.name = me.to_string();
        }
        rows
    }

    fn apply_snapshots(&mut self, snapshots: impl IntoIterator<Item = Snapshot>) {
        for snapshot in snapshots {
            if Some(snapshot.room) == self.room_hash {
                self.table.apply_snapshot(
                    self.elapsed_millis(snapshot.at),
                    &snapshot.entries,
                    self.own,
                );
            }
        }
    }

    fn saved_pane(&mut self, database: Option<&History>, live: PartyPane) -> PartyPane {
        let Some(database) = database else {
            self.page = 0;
            return live;
        };
        let pages = *self
            .pages
            .get_or_insert_with(|| database.party_count(self.fight));
        self.page = self.page.min(pages);
        let record = match self.page {
            0 => None,
            page_number => database.party_page(self.fight, page_number - 1),
        };
        let Some(record) = record else {
            self.page = 0;
            return PartyPane { pages, ..live };
        };
        record_to_pane(record, &live, self.page, pages)
    }

    fn follow_game(&mut self, game_state: &GameState, room: Option<&str>) {
        if game_state.fight_start != self.fight {
            if game_state.fight_start != 0 {
                self.table.clear();
                self.page = 0;
                self.meta = FightMeta::from_game(game_state);
            }
            self.fight = game_state.fight_start;
            self.pages = None;
        } else if game_state.fight_start != 0 {
            self.meta.refresh(game_state);
        }
        if game_state.boss.is_some() {
            self.progress = game_state.progress;
        }
        if self.roster_sequence != Some(game_state.roster_sequence) {
            self.roster_sequence = Some(game_state.roster_sequence);
            let names = match room {
                Some(location) => game_state
                    .roster
                    .iter()
                    .map(|(user, name)| (member_hash(location, user), name.clone()))
                    .collect(),
                None => Vec::new(),
            };
            self.table.set_names(names);
        }
    }
}

struct PartyCommit {
    at: Instant,
    clock: u64,
    link: Link,
    is_ready: bool,
    is_reset: bool,
}

impl App {
    pub(crate) fn set_party(&mut self, is_on: bool) {
        self.flags.set(Flag::Party, is_on);
        let _ = self.game_state.take_pending_end_totals();
        if !is_on {
            self.party.table.clear();
            self.party.post_wipe = None;
            self.party.relay.share_run(None, 0);
            self.party.peer_sync.reset();
            self.game_state.drop_borrowed();
        }
    }

    pub(crate) fn poll_party(&mut self) -> bool {
        if !self.flags.has(Flag::Party) && !self.party.pane.is_enabled {
            return false;
        }
        let is_in_world = self.flags.has(Flag::VrcRunning) && self.game_state.is_in_ecliptica();
        let want = relay::want(
            self.flags.has(Flag::Party) && is_in_world,
            self.game_state.location.as_deref(),
            self.game_state.me_user_id.as_deref(),
        );
        let clock = self.now();
        let end_totals = want
            .as_ref()
            .and_then(|_| self.game_state.take_pending_end_totals());
        let damage =
            end_totals.or_else(|| want.as_ref().and(relay_totals(&self.game_state, clock)));
        let relay = self.party.relay;
        relay.sync(want.clone(), damage);
        if end_totals.is_some() {
            relay.sync(want.clone(), None);
        }
        relay.share_run(want.as_ref().and_then(|_| self.game_state.summary()), clock);
        let mut poll = relay.poll();
        self.catch_up(want.as_ref(), &std::mem::take(&mut poll.runs), clock);
        self.party_step_with_end(Instant::now(), want.as_ref(), Some(poll), end_totals)
    }

    pub(super) fn catch_up(&mut self, want: Option<&Want>, runs: &[PeerRun], now: u64) {
        self.party
            .peer_sync
            .catch_up(&mut self.game_state, want, runs, now);
    }

    pub(super) fn run_sync(&self, at: Instant) -> RunSync {
        self.party.peer_sync.status(
            at,
            self.party.pane.link,
            self.party.table.others(),
            self.game_state.should_load_history(),
        )
    }

    #[cfg(test)]
    pub(super) fn party_step(
        &mut self,
        at: Instant,
        want: Option<&Want>,
        poll: Option<Poll>,
    ) -> bool {
        let end_totals = self.game_state.take_pending_end_totals();
        self.party_step_with_end(at, want, poll, end_totals)
    }

    pub(super) fn party_step_with_end(
        &mut self,
        at: Instant,
        want: Option<&Want>,
        poll: Option<Poll>,
        end_totals: Option<Totals>,
    ) -> bool {
        let clock = self.now();
        let game_state = &self.game_state;
        let party = &mut self.party;
        let now = party.elapsed_millis(at);
        let room = game_state
            .location
            .as_deref()
            .filter(|location| location.starts_with("wrld_"));
        let has_moved = room != party.room.as_deref();
        let is_new_fight = game_state.fight_start != party.fight && game_state.fight_start != 0;
        let has_ended = game_state.fight_start == 0 && party.fight != 0;
        let (link, session, mut snapshots) = match poll {
            Some(poll) => (poll.link, poll.session, poll.snapshots),
            None => (Link::Off, party.session, Vec::new()),
        };
        let is_same_room = want.is_some_and(|wanted| room == Some(wanted.location.as_str()));
        if has_ended && !has_moved {
            if link == Link::Connected && is_same_room {
                party.apply_snapshots(snapshots.drain(..));
            }
            if let Some(own) = party.own.filter(|_| self.flags.has(Flag::Party))
                && end_totals.is_some()
            {
                party.table.set_own(now, own, end_totals);
            }
            if self.flags.has(Flag::Party) {
                party.live.rows = party.table_rows(now, game_state.me.as_deref());
            }
            party.close_fight(game_state);
            party.save(self.archive.database.as_mut());
            party.post_wipe = PostWipe::from_closed(
                party.fight,
                at + Duration::from_millis(POST_WIPE_MERGE_MS),
                party.progress,
                party.live.fight.as_ref(),
                &party.meta,
            );
        } else if has_moved || is_new_fight || has_ended {
            if has_ended {
                party.close_fight(game_state);
            }
            party.save(self.archive.database.as_mut());
            party.post_wipe = None;
        }
        if has_moved {
            party.table.reset_room();
            party.room = room.map(str::to_string);
            party.room_hash = room.map(room_hash);
            party.roster_sequence = None;
        }
        if has_moved || party.own_user_id != game_state.me_user_id {
            party.own_user_id = game_state.me_user_id.clone();
            party.own = room
                .zip(game_state.me_user_id.as_deref())
                .map(|(location, user)| member_hash(location, user));
        }
        party.follow_game(game_state, room);
        if party.pane.link == Link::Connected
            && (link != Link::Connected || session != party.session)
        {
            party.table.disconnected(now);
        }
        party.session = session;
        if link == Link::Connected && is_same_room {
            party.apply_snapshots(snapshots);
        }
        if let Some(own) = party.own.filter(|_| self.flags.has(Flag::Party)) {
            party
                .table
                .set_own(now, own, relay_totals(game_state, clock));
        }
        self.commit_party_pane(&PartyCommit {
            at,
            clock,
            link,
            is_ready: want.is_some(),
            is_reset: has_moved || is_new_fight,
        })
    }

    fn commit_party_pane(&mut self, commit: &PartyCommit) -> bool {
        let game_state = &self.game_state;
        let party = &mut self.party;
        let now = party.elapsed_millis(commit.at);
        let rows = if self.flags.has(Flag::Party) {
            party.table_rows(now, game_state.me.as_deref())
        } else {
            Vec::new()
        };
        let live = PartyPane {
            is_enabled: self.flags.has(Flag::Party),
            is_ready: commit.is_ready,
            link: commit.link,
            present_count: if game_state.fight_start != 0 {
                party.meta.here
            } else {
                game_state.roster.len()
            },
            fight: party_fight(game_state, commit.clock),
            rows,
            mode: party.mode,
            ..PartyPane::default()
        };
        if party.post_wipe.as_ref().is_some_and(|window| {
            commit.at > window.until || commit.is_reset || !self.flags.has(Flag::Party)
        }) {
            party.post_wipe = None;
        }
        if let Some(window) = party.post_wipe.as_ref()
            && let Some(record) = window.record(&live.rows)
        {
            party.save_record(self.archive.database.as_mut(), record);
        }
        let is_over = live.fight.as_ref().is_some_and(|fight| !fight.is_live)
            && !is_between_phases(game_state);
        party.live = live.clone();
        if is_over {
            party.save(self.archive.database.as_mut());
        }
        let pane = party.saved_pane(self.archive.database.as_ref(), live);
        let has_changed = pane != party.pane;
        party.pane = pane;
        has_changed
    }

    pub(crate) fn party_toggle(&mut self) {
        if self.party_window.is_visible {
            self.party_close();
        } else {
            self.party_open();
        }
    }

    pub(crate) fn party_open(&mut self) {
        let window = &mut self.party_window;
        window.is_visible = true;
        window.alpha = 0;
        window.alpha_shown = 0;
        window.opened_at = Some(Instant::now());
    }

    pub(crate) fn party_close(&mut self) {
        let window = &mut self.party_window;
        window.is_visible = false;
        window.hover = None;
        window.pressed = None;
    }

    pub(crate) fn party_hit(&self, left: i32, top: i32) -> Option<PartyHit> {
        let pane = &self.party.pane;
        self.party_window.renderer.party_hit_test(
            left,
            top,
            crate::hud::render::Pointer::Mouse,
            PartyHitOptions {
                has_pager: pane.pages > 0,
                has_mode: pane.has_boss_totals(),
                has_copy: !pane.rows.is_empty(),
                row_count: pane.board().len(),
            },
        )
    }

    pub(crate) fn party_set_hover(&mut self, over: Option<PartyHit>) -> bool {
        let window = &mut self.party_window;
        if over == window.hover {
            return false;
        }
        window.hover = over;
        window.hover_at = over.map(|_| Instant::now());
        true
    }

    pub(crate) fn party_tip(&self) -> Option<PartyHit> {
        let window = &self.party_window;
        window.hover.filter(|_| is_tip_ready(window.hover_at))
    }

    pub(crate) fn party_activate(&mut self, hit: PartyHit) -> bool {
        match hit {
            PartyHit::Close => {
                self.party_close();
                true
            }
            PartyHit::Toggle => {
                self.set_party(!self.flags.has(Flag::Party));
                self.poll_party();
                true
            }
            PartyHit::Older | PartyHit::Newer => {
                let party = &mut self.party;
                let pages = party.pane.pages;
                party.page = match hit {
                    PartyHit::Older => (party.page + 1).min(pages),
                    _ => party.page.saturating_sub(1),
                };
                let live = party.live.clone();
                let pane = party.saved_pane(self.archive.database.as_ref(), live);
                let has_changed = pane != party.pane;
                party.pane = pane;
                has_changed
            }
            PartyHit::Mode => {
                let next = match self.party.mode {
                    DamageMode::Total => DamageMode::Boss,
                    DamageMode::Boss => DamageMode::Total,
                };
                self.party.mode = next;
                self.party.live.mode = next;
                self.party.pane.mode = next;
                true
            }
            PartyHit::Copy => {
                let Some(text) = crate::hud::summary::format_party_summary(&self.party.pane) else {
                    return false;
                };
                if crate::hud::clipboard::copy_text(&text) {
                    self.party_window.copied_at = Some(Instant::now());
                    self.party_window.was_copied = true;
                    true
                } else {
                    false
                }
            }
            PartyHit::Status | PartyHit::Rank | PartyHit::Board | PartyHit::Row(_) => false,
        }
    }

    pub(crate) fn is_party_copied(&self) -> bool {
        self.party_window
            .copied_at
            .is_some_and(|at| at.elapsed().as_millis() < COPIED_MS)
    }

    pub(super) fn is_party_vr_shown(&self) -> bool {
        self.party_window.is_visible
            && self.flags.has(Flag::Party)
            && self.environment() == Environment::InWorld
    }

    pub(crate) fn render_party(&mut self) {
        let is_copied = self.is_party_copied();
        let view = PartyView {
            pane: &self.party.pane,
            hover: self.party_window.hover,
            pressed: self.party_window.pressed,
            tip: self.party_tip(),
            is_vr: false,
            is_copied,
        };
        self.party_window.renderer.draw_party(&view);
    }

    fn render_party_vr(&mut self) {
        let view = PartyView {
            pane: &self.party.pane,
            hover: None,
            pressed: None,
            tip: None,
            is_vr: true,
            is_copied: false,
        };
        let window = &mut self.party_window;
        window.renderer.draw_party(&view);
        window.renderer.rgba(&mut window.vr_rgba);
    }

    pub(super) fn tick_party(&mut self, has_changed: bool) -> (bool, bool) {
        let is_vr_shown = self.is_party_vr_shown();
        let is_copied = self.is_party_copied();
        if !is_copied {
            self.party_window.copied_at = None;
        }
        let window = &self.party_window;
        let is_tip_pending = window.hover.is_some() && self.party_tip().is_none();
        let fade = timed(window.opened_at, FADE_MS);
        let alpha = crate::numeric::to_u8(ease_out_cubic(fade) * f32::from(self.alpha_byte()));
        let tip = self.party_tip();
        let has_tip_changed = tip != window.last_tip;
        let has_copied_changed = is_copied != window.was_copied;
        let is_animating = window.is_visible && (fade < 1.0 || is_tip_pending);
        let should_redraw = has_changed || is_animating || has_tip_changed || has_copied_changed;
        let should_draw_vr = is_vr_shown && (has_changed || self.party_window.vr_rgba.is_empty());
        if should_draw_vr {
            self.render_party_vr();
        }
        let window = &mut self.party_window;
        window.alpha = alpha;
        window.last_tip = tip;
        window.was_copied = is_copied;
        let is_visible = window.is_visible;
        if is_visible && (should_redraw || should_draw_vr) {
            self.render_party();
        }
        let window = &self.party_window;
        self.vr.submit_party(&crate::vr::Panel {
            rgba: &window.vr_rgba,
            width: window.renderer.width.cast_unsigned(),
            height: window.renderer.height.cast_unsigned(),
            has_changed: should_draw_vr,
            is_visible: is_vr_shown,
            alpha: f32::from(self.alpha) / 100.0,
            scale: self.scale,
        });
        (
            is_animating,
            is_visible && (should_redraw || should_draw_vr),
        )
    }
}
