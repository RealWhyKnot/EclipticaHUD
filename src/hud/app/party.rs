use super::App;
use super::animation::{FADE_MS, timed};
use crate::game::names::boss_name;
use crate::game::run::base_name;
use crate::game::state::{GameState, Summary};
use crate::history::{History, PartyRecord, SavedRow};
use crate::hud::flags::Flag;
use crate::hud::render::{
    Environment, PartyFight, PartyHit, PartyPane, PartyView, RunSync, ease_out_cubic, is_tip_ready,
};
use crate::relay::party::{Party, PartyRow};
use crate::relay::proto::{Member, Room, Totals, member_hash, room_hash};
use crate::relay::{self, Link, PeerRun, Poll, Relay, Want};
use std::time::Instant;

const PEER_RUN_SECS: u64 = 600;
const PEER_RUNS: usize = 8;
const SYNC_WAIT_MS: u128 = 30_000;
const SYNCED_MS: u128 = 8_000;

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
    roster_sequence: Option<u64>,
    saved: Option<PartyRecord>,
    page: usize,
    pages: Option<usize>,
    peer_room: Option<Room>,
    peer_runs: Vec<(u64, Summary)>,
    sync_since: Option<Instant>,
    synced_at: Option<Instant>,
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
            roster_sequence: None,
            saved: None,
            page: 0,
            pages: None,
            peer_room: None,
            peer_runs: Vec::new(),
            sync_since: None,
            synced_at: None,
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
        let pane = &self.live;
        let fight = pane.fight.as_ref()?;
        let is_shared = pane.rows.iter().any(|row| !row.is_local_player);
        if self.fight == 0 || !is_shared {
            return None;
        }
        Some(PartyRecord {
            at: self.fight,
            boss: fight.name.clone(),
            progress: self.progress,
            secs: fight.secs,
            is_down: fight.is_down,
            present_count: pane.present_count,
            rows: pane
                .rows
                .iter()
                .map(|row| SavedRow {
                    name: row.name.clone(),
                    is_local_player: row.is_local_player,
                    dealt: row.damage,
                    taken: row.taken,
                })
                .collect(),
        })
    }

    fn close_fight(&mut self, game_state: &GameState) {
        let Some(fight) = self.live.fight.as_mut() else {
            return;
        };
        let last = game_state.runs.last().and_then(|run| run.fights.last());
        if let Some((last, end)) = last.and_then(|closed| {
            closed
                .end_timestamp
                .map(|end_timestamp| (closed, end_timestamp))
        }) {
            fight.secs = end.saturating_sub(self.fight);
            fight.is_down = last.kill.is_some() && !last.is_lost;
        }
        fight.is_live = false;
    }

    fn save(&mut self, database: Option<&mut History>) {
        let Some(database) = database else {
            return;
        };
        let Some(record) = self
            .record()
            .filter(|record| self.saved.as_ref() != Some(record))
        else {
            return;
        };
        database.save_party(&record);
        self.saved = Some(record);
        self.pages = None;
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
        PartyPane {
            present_count: record.present_count,
            fight: Some(PartyFight {
                name: record.boss,
                secs: record.secs,
                is_live: false,
                is_down: record.is_down,
            }),
            rows: record
                .rows
                .into_iter()
                .map(|row| PartyRow {
                    name: row.name,
                    is_local_player: row.is_local_player,
                    is_live: true,
                    damage: row.dealt,
                    taken: row.taken,
                    life: 0,
                    share: None,
                    dps: 0,
                })
                .collect(),
            saved: Some(record.at),
            page: self.page,
            pages,
            ..live
        }
    }

    fn follow_game(&mut self, game_state: &GameState, room: Option<&str>) {
        if game_state.fight_start != self.fight {
            if game_state.fight_start != 0 {
                self.table.clear();
                self.page = 0;
            }
            self.fight = game_state.fight_start;
            self.pages = None;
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

fn relay_totals(game_state: &GameState, now: u64) -> Option<Totals> {
    game_state.relay_damage().map(|damage| Totals {
        life: game_state.life(now).wire(),
        ..Totals::from(damage)
    })
}

impl App {
    pub(crate) fn set_party(&mut self, is_on: bool) {
        self.flags.set(Flag::Party, is_on);
        if !is_on {
            self.party.table.clear();
            self.party.relay.share_run(None, 0);
            self.party.peer_room = None;
            self.party.peer_runs.clear();
            self.party.sync_since = None;
            self.party.synced_at = None;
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
        let damage = want.as_ref().and(relay_totals(&self.game_state, clock));
        let relay = self.party.relay;
        relay.sync(want.clone(), damage);
        relay.share_run(want.as_ref().and_then(|_| self.game_state.summary()), clock);
        let mut poll = relay.poll();
        self.catch_up(want.as_ref(), &std::mem::take(&mut poll.runs), clock);
        self.party_step(Instant::now(), want.as_ref(), Some(poll))
    }

    pub(super) fn catch_up(&mut self, want: Option<&Want>, runs: &[PeerRun], now: u64) {
        let party = &mut self.party;
        let room = want.map(Want::room);
        if party.peer_room != room {
            party.peer_room = room;
            party.peer_runs.clear();
            party.sync_since = None;
            party.synced_at = None;
        }
        let Some(room) = room else {
            return;
        };
        if !self.game_state.should_load_history() {
            party.sync_since = None;
        } else if party.sync_since.is_none() {
            party.sync_since = Some(Instant::now());
        }
        for run in runs.iter().filter(|run| run.room == room) {
            if let Some(summary) = run.summary(now) {
                if party.peer_runs.len() >= PEER_RUNS {
                    party.peer_runs.remove(0);
                }
                party.peer_runs.push((now, summary));
            }
        }
        let game_state = &mut self.game_state;
        let mut has_caught_up = false;
        party.peer_runs.retain(|(at, summary)| {
            now < at + PEER_RUN_SECS
                && match game_state.catch_up(summary) {
                    None => true,
                    Some(applied) => {
                        has_caught_up |= applied;
                        false
                    }
                }
        });
        if has_caught_up {
            party.synced_at = Some(Instant::now());
        }
    }

    pub(super) fn run_sync(&self, at: Instant) -> RunSync {
        let party = &self.party;
        let since = |instant: Option<Instant>| {
            instant.map(|instant| at.saturating_duration_since(instant).as_millis())
        };
        if since(party.synced_at).is_some_and(|milliseconds| milliseconds < SYNCED_MS) {
            return RunSync::Done;
        }
        let is_waiting = party.peer_room.is_some()
            && party.synced_at.is_none()
            && party.pane.link == Link::Connected
            && party.table.others() > 0
            && self.game_state.should_load_history()
            && since(party.sync_since).is_some_and(|milliseconds| milliseconds < SYNC_WAIT_MS);
        if is_waiting {
            RunSync::Waiting
        } else {
            RunSync::Idle
        }
    }

    pub(super) fn party_step(
        &mut self,
        at: Instant,
        want: Option<&Want>,
        poll: Option<Poll>,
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
        if has_ended {
            party.close_fight(game_state);
        }
        if has_moved || is_new_fight || has_ended {
            party.save(self.archive.database.as_mut());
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
        let (link, session, snapshots) = match poll {
            Some(poll) => (poll.link, poll.session, poll.snapshots),
            None => (Link::Off, party.session, Vec::new()),
        };
        if party.pane.link == Link::Connected
            && (link != Link::Connected || session != party.session)
        {
            party.table.disconnected(now);
        }
        party.session = session;
        let is_same_room = want.is_some_and(|wanted| room == Some(wanted.location.as_str()));
        if link == Link::Connected && is_same_room {
            for snapshot in snapshots {
                if Some(snapshot.room) == party.room_hash {
                    party.table.apply_snapshot(
                        party.elapsed_millis(snapshot.at),
                        &snapshot.entries,
                        party.own,
                    );
                }
            }
        }
        if let Some(own) = party.own.filter(|_| self.flags.has(Flag::Party)) {
            party
                .table
                .set_own(now, own, relay_totals(game_state, clock));
        }
        let mut rows = if self.flags.has(Flag::Party) {
            party.table.view(now)
        } else {
            Vec::new()
        };
        let me = game_state.me.as_deref().unwrap_or("You");
        for row in rows
            .iter_mut()
            .filter(|candidate| candidate.is_local_player)
        {
            row.name = me.to_string();
        }
        let live = PartyPane {
            is_enabled: self.flags.has(Flag::Party),
            is_ready: want.is_some(),
            link,
            present_count: game_state.roster.len(),
            fight: party_fight(game_state, clock),
            rows,
            ..PartyPane::default()
        };
        let is_over = live.fight.as_ref().is_some_and(|fight| !fight.is_live);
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
        self.party_window.renderer.party_hit_test(
            left,
            top,
            crate::hud::render::Pointer::Mouse,
            self.party.pane.pages > 0,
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
            PartyHit::Status | PartyHit::Rank | PartyHit::Board => false,
        }
    }

    pub(super) fn is_party_vr_shown(&self) -> bool {
        self.party_window.is_visible
            && self.flags.has(Flag::Party)
            && self.environment() == Environment::InWorld
    }

    pub(crate) fn render_party(&mut self) {
        let view = PartyView {
            pane: &self.party.pane,
            hover: self.party_window.hover,
            pressed: self.party_window.pressed,
            tip: self.party_tip(),
            is_vr: false,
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
        };
        let window = &mut self.party_window;
        window.renderer.draw_party(&view);
        window.renderer.rgba(&mut window.vr_rgba);
    }

    pub(super) fn tick_party(&mut self, has_changed: bool) -> (bool, bool) {
        let is_vr_shown = self.is_party_vr_shown();
        let window = &self.party_window;
        let is_tip_pending = window.hover.is_some() && self.party_tip().is_none();
        let fade = timed(window.opened_at, FADE_MS);
        let alpha = crate::numeric::to_u8(ease_out_cubic(fade) * f32::from(self.alpha_byte()));
        let tip = self.party_tip();
        let has_tip_changed = tip != window.last_tip;
        let is_animating = window.is_visible && (fade < 1.0 || is_tip_pending);
        let should_redraw = has_changed || is_animating || has_tip_changed;
        let should_draw_vr = is_vr_shown && (has_changed || self.party_window.vr_rgba.is_empty());
        if should_draw_vr {
            self.render_party_vr();
        }
        let window = &mut self.party_window;
        window.alpha = alpha;
        window.last_tip = tip;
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

fn party_fight(game_state: &GameState, now: u64) -> Option<PartyFight> {
    if game_state.fight_start == 0 {
        return None;
    }
    let last = game_state.runs.last().and_then(|run| run.fights.last());
    let name = game_state
        .boss
        .as_deref()
        .or(last.map(|fight| fight.name.as_str()))?;
    let is_live = game_state.boss.is_some();
    let end = match (is_live, last.and_then(|fight| fight.end_timestamp)) {
        (false, Some(end)) => end,
        _ => now,
    };
    Some(PartyFight {
        name: boss_name(base_name(name)).to_string(),
        secs: end.saturating_sub(game_state.fight_start),
        is_live,
        is_down: !is_live && last.is_some_and(|fight| fight.end_timestamp.is_some()),
    })
}
