use super::GameState;
use std::collections::HashSet;

const FIRST_KIND: u32 = 90;
const KIND_COUNT: u32 = 4;
const AGREEING_SIGHTINGS: u8 = 2;

pub(super) struct Summons {
    named: HashSet<u32>,
    first_kind: u32,
    sighting: Option<(u32, u8)>,
    spawned_at: u64,
    spawned: Vec<u32>,
}

impl Default for Summons {
    fn default() -> Summons {
        Summons {
            named: HashSet::new(),
            first_kind: FIRST_KIND,
            sighting: None,
            spawned_at: 0,
            spawned: Vec::new(),
        }
    }
}

impl Summons {
    pub(super) fn is_summon(&self, kind: u32) -> bool {
        self.named.contains(&kind)
            || (self.first_kind..self.first_kind.saturating_add(KIND_COUNT)).contains(&kind)
    }

    pub(super) fn name(&mut self, kind: u32) {
        self.named.insert(kind);
    }

    pub(super) fn spawn(&mut self, timestamp: u64, kind: u32) {
        if self.spawned_at != timestamp {
            self.spawned_at = timestamp;
            self.spawned.clear();
        }
        self.spawned.push(kind);
    }

    pub(super) fn owned(&mut self, timestamp: u64, number: u32) -> bool {
        let [kind] = self.spawned[..] else {
            return false;
        };
        if self.spawned_at != timestamp || !(1..=KIND_COUNT).contains(&number) {
            return false;
        }
        let Some(first_kind) = kind.checked_sub(number - 1) else {
            return false;
        };
        let count = match self.sighting {
            Some((seen, count)) if seen == first_kind => count.saturating_add(1),
            _ => 1,
        };
        self.sighting = Some((first_kind, count));
        if count < AGREEING_SIGHTINGS || first_kind == self.first_kind {
            return false;
        }
        self.first_kind = first_kind;
        true
    }
}

impl GameState {
    pub(super) fn drop_summons(&mut self) {
        let summons = &self.summons;
        let count = self.alive.len();
        self.alive.retain(|_, kind| !summons.is_summon(*kind));
        if self.alive.is_empty() && count > 0 {
            self.clear_timestamp = self.last_clear;
            self.seen.has_enemy &= self.last_clear.is_some();
        }
    }
}
