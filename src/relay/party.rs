use super::proto::{MAX_MEMBERS, Member, Totals};
use std::collections::VecDeque;

pub(crate) const DPS_WINDOW_MS: u64 = 10_000;
const MAX_SAMPLES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct PartyRow {
    pub name: String,
    pub is_local_player: bool,
    pub is_live: bool,
    pub damage: u64,
    pub taken: u64,
    pub life: u8,
    pub share: Option<u32>,
    pub dps: u64,
    pub boss_strike: u64,
    pub boss_non_strike: u64,
    pub max_dealt: u32,
    pub flags: u8,
    pub class_id: u8,
}

#[derive(Debug)]
struct Row {
    hash: Member,
    is_local_player: bool,
    is_live: bool,
    damage: u64,
    taken: u64,
    life: u8,
    boss_strike: u64,
    boss_non_strike: u64,
    max_dealt: u32,
    flags: u8,
    class_id: u8,
    frozen_dps: u64,
    frozen_at: u64,
    samples: VecDeque<(u64, u64)>,
}

impl Row {
    fn new(hash: Member, is_local_player: bool, now: u64, totals: Totals) -> Self {
        let damage = totals.dealt;
        Row {
            hash,
            is_local_player,
            is_live: true,
            damage,
            taken: totals.taken,
            life: totals.life,
            boss_strike: totals.boss_strike,
            boss_non_strike: totals.boss_non_strike,
            max_dealt: totals.max_dealt,
            flags: totals.flags,
            class_id: totals.class_id,
            frozen_dps: 0,
            frozen_at: 0,
            samples: VecDeque::from([(now, damage)]),
        }
    }

    fn update(&mut self, now: u64, totals: Totals) {
        let damage = totals.dealt;
        self.taken = totals.taken;
        self.life = totals.life;
        self.boss_strike = totals.boss_strike;
        self.boss_non_strike = totals.boss_non_strike;
        self.max_dealt = totals.max_dealt;
        self.flags = totals.flags;
        self.class_id = totals.class_id;
        if !self.is_live || damage < self.damage {
            self.samples.clear();
            self.samples.push_back((now, damage));
        } else if damage != self.damage {
            self.samples.push_back((now, damage));
        }
        self.is_live = true;
        self.damage = damage;
        self.prune(now);
    }

    fn prune(&mut self, now: u64) {
        while self.samples.len() > 1 && self.samples[1].0 + DPS_WINDOW_MS <= now {
            self.samples.pop_front();
        }
        while self.samples.len() > MAX_SAMPLES {
            self.samples.pop_front();
        }
    }

    fn freeze(&mut self, now: u64) {
        if self.is_live {
            let last = self.samples.back().map_or(now, |sample| sample.0).min(now);
            self.frozen_dps = self.live_dps(last);
            self.frozen_at = now;
            self.is_live = false;
        }
    }

    fn live_dps(&self, now: u64) -> u64 {
        let Some(&(first_time, first_damage)) = self.samples.front() else {
            return 0;
        };
        let (base, span) = match self
            .samples
            .iter()
            .rev()
            .find(|sample| sample.0 + DPS_WINDOW_MS <= now)
        {
            Some(&(_, damage)) => (damage, DPS_WINDOW_MS),
            None => (
                first_damage,
                now.saturating_sub(first_time).clamp(1000, DPS_WINDOW_MS),
            ),
        };
        self.damage.saturating_sub(base) * 1000 / span
    }

    fn dps(&self, now: u64) -> u64 {
        if self.is_live {
            self.live_dps(now)
        } else {
            self.frozen_dps
        }
    }
}

#[derive(Default, Debug)]
pub(crate) struct Party {
    rows: Vec<Row>,
    names: Vec<(Member, String)>,
    gone: Vec<(Member, String)>,
}

impl Party {
    pub(crate) fn reset_room(&mut self) {
        self.rows.clear();
        self.names.clear();
        self.gone.clear();
    }

    pub(crate) fn clear(&mut self) {
        self.rows.clear();
        self.gone.clear();
    }

    pub(crate) fn set_names(&mut self, names: Vec<(Member, String)>) {
        let old = std::mem::replace(&mut self.names, names);
        let keep = |hash: &Member, names: &[(Member, String)], rows: &[Row]| {
            !names.iter().any(|(known, _)| known == hash)
                && rows
                    .iter()
                    .any(|row| !row.is_local_player && row.hash == *hash)
        };
        self.gone
            .retain(|(hash, _)| keep(hash, &self.names, &self.rows));
        for (hash, name) in old {
            if keep(&hash, &self.names, &self.rows)
                && !self.gone.iter().any(|(gone, _)| *gone == hash)
            {
                self.gone.push((hash, name));
            }
        }
    }

    fn name(&self, hash: Member) -> Option<&String> {
        self.names
            .iter()
            .chain(self.gone.iter())
            .find(|(member, _)| *member == hash)
            .map(|(_, name)| name)
    }

    pub(crate) fn others(&self) -> usize {
        self.rows.iter().filter(|row| !row.is_local_player).count()
    }

    pub(crate) fn apply_snapshot(
        &mut self,
        now: u64,
        entries: &[(Member, Totals)],
        own: Option<Member>,
    ) {
        for row in self.rows.iter_mut().filter(|row| !row.is_local_player) {
            if !entries.iter().any(|(hash, _)| *hash == row.hash) {
                row.freeze(now);
            }
        }
        for &(hash, totals) in entries {
            if Some(hash) == own {
                continue;
            }
            if let Some(row) = self
                .rows
                .iter_mut()
                .find(|row| !row.is_local_player && row.hash == hash)
            {
                row.update(now, totals);
            } else {
                if self.others() >= MAX_MEMBERS {
                    let Some(index) = self.oldest_frozen() else {
                        continue;
                    };
                    self.rows.remove(index);
                }
                self.rows.push(Row::new(hash, false, now, totals));
            }
        }
    }

    pub(crate) fn disconnected(&mut self, now: u64) {
        for row in self.rows.iter_mut().filter(|row| !row.is_local_player) {
            row.freeze(now);
        }
    }

    pub(crate) fn set_own(&mut self, now: u64, hash: Member, totals: Option<Totals>) {
        let own = self.rows.iter_mut().find(|row| row.is_local_player);
        match (own, totals) {
            (Some(row), Some(totals)) if row.hash == hash => row.update(now, totals),
            (Some(row), None) => row.freeze(now),
            (_, Some(totals)) => {
                self.rows.retain(|row| !row.is_local_player);
                self.rows.push(Row::new(hash, true, now, totals));
            }
            (None, None) => {}
        }
    }

    fn oldest_frozen(&self) -> Option<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| !row.is_local_player && !row.is_live)
            .min_by_key(|(_, row)| {
                (
                    row.frozen_at,
                    row.samples.back().map_or(0, |sample| sample.0),
                )
            })
            .map(|(index, _)| index)
    }

    pub(crate) fn view(&self, now: u64) -> Vec<PartyRow> {
        let mut shown: Vec<(&Row, String)> = self
            .rows
            .iter()
            .filter_map(|row| {
                if row.is_local_player {
                    Some((row, "you".to_string()))
                } else {
                    self.name(row.hash).map(|name| (row, name.clone()))
                }
            })
            .collect();
        shown.sort_by(|(left, _), (right, _)| {
            right
                .damage
                .cmp(&left.damage)
                .then(right.is_local_player.cmp(&left.is_local_player))
        });
        let total: u64 = shown.iter().map(|(row, _)| row.damage).sum();
        let mut out = Vec::with_capacity(shown.len());
        for (row, name) in shown {
            out.push(PartyRow {
                name,
                is_local_player: row.is_local_player,
                is_live: row.is_live,
                damage: row.damage,
                taken: row.taken,
                life: row.life,
                share: (total > 0).then(|| {
                    crate::numeric::to_u32(
                        (u128::from(row.damage) * 100 + u128::from(total) / 2) / u128::from(total),
                    )
                }),
                dps: row.dps(now),
                boss_strike: row.boss_strike,
                boss_non_strike: row.boss_non_strike,
                max_dealt: row.max_dealt,
                flags: row.flags,
                class_id: row.class_id,
            });
        }
        if out.len() > MAX_MEMBERS {
            let mut others =
                MAX_MEMBERS - out.iter().filter(|row| row.is_local_player).count().min(1);
            out.retain(|row| {
                row.is_local_player || {
                    let should_keep = others > 0;
                    others = others.saturating_sub(1);
                    should_keep
                }
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dealt(amount: u64) -> Totals {
        Totals::from((amount, 0))
    }

    impl Party {
        fn snapshot(&mut self, now: u64, entries: &[(Member, u64)], own: Option<Member>) {
            let full: Vec<_> = entries
                .iter()
                .map(|&(hash, amount)| (hash, dealt(amount)))
                .collect();
            self.apply_snapshot(now, &full, own);
        }

        fn own(&mut self, now: u64, hash: Member, damage: Option<u64>) {
            self.set_own(now, hash, damage.map(dealt));
        }
    }

    const MEMBER_A: Member = [1; 8];
    const MEMBER_B: Member = [2; 8];
    const MEMBER_C: Member = [3; 8];
    const OWN_MEMBER: Member = [9; 8];

    fn row<'view>(view: &'view [PartyRow], name: &str) -> &'view PartyRow {
        view.iter().find(|row| row.name == name).unwrap()
    }

    fn names(list: &[(Member, &str)]) -> Vec<(Member, String)> {
        list.iter()
            .map(|(hash, name)| (*hash, name.to_string()))
            .collect()
    }

    fn named() -> Party {
        let mut party = Party::default();
        party.set_names(names(&[
            (MEMBER_A, "Ann"),
            (MEMBER_B, "Ben"),
            (MEMBER_C, "Cat"),
        ]));
        party
    }

    #[test]
    fn dps_from_snapshot_deltas() {
        let mut party = named();
        party.snapshot(0, &[(MEMBER_A, 5000)], None);
        assert_eq!(party.view(0)[0].dps, 0);
        for second in 1..=20u64 {
            party.snapshot(second * 1000, &[(MEMBER_A, 5000 + second * 300)], None);
        }
        let view = party.view(20_000);
        assert_eq!(view[0].damage, 11_000);
        assert_eq!(view[0].dps, 300);
        let mut other_party = named();
        other_party.snapshot(0, &[(MEMBER_A, 0)], None);
        other_party.snapshot(1000, &[(MEMBER_A, 1000)], None);
        other_party.snapshot(2000, &[(MEMBER_A, 2000)], None);
        assert_eq!(other_party.view(2000)[0].dps, 1000);
        assert_eq!(other_party.view(4000)[0].dps, 500);
        assert_eq!(other_party.view(12_000)[0].dps, 0);
    }

    #[test]
    fn dps_window_is_ten_seconds_not_the_hud_window() {
        let mut party = named();
        party.snapshot(0, &[(MEMBER_A, 0)], None);
        party.snapshot(1000, &[(MEMBER_A, 10_000)], None);
        assert_eq!(party.view(1000)[0].dps, 10_000);
        assert_eq!(party.view(5000)[0].dps, 2000);
        assert_eq!(party.view(10_999)[0].dps, 1000);
        assert_eq!(party.view(11_000)[0].dps, 0);
    }

    #[test]
    fn damage_reset_restarts_samples() {
        let mut party = named();
        party.snapshot(0, &[(MEMBER_A, 0)], None);
        party.snapshot(5000, &[(MEMBER_A, 50_000)], None);
        party.snapshot(6000, &[(MEMBER_A, 100)], None);
        let view = party.view(6000);
        assert_eq!(view[0].damage, 100);
        assert_eq!(view[0].dps, 0);
    }

    #[test]
    fn rows_freeze_when_missing_from_snapshot() {
        let mut party = named();
        party.snapshot(0, &[(MEMBER_A, 0), (MEMBER_B, 0)], None);
        party.snapshot(2000, &[(MEMBER_A, 4000), (MEMBER_B, 1000)], None);
        party.snapshot(3000, &[(MEMBER_A, 6000)], None);
        let view = party.view(3000);
        assert!(row(&view, "Ann").is_live);
        let ben = row(&view, "Ben").clone();
        assert!(!ben.is_live);
        assert_eq!((ben.damage, ben.dps), (1000, 500));
        let later = party.view(60_000);
        assert_eq!(row(&later, "Ben").dps, 500);
        assert_eq!(row(&later, "Ben").damage, 1000);
        party.snapshot(61_000, &[(MEMBER_B, 9000)], None);
        let back = party.view(61_000);
        let ben = row(&back, "Ben");
        assert!(ben.is_live);
        assert_eq!((ben.damage, ben.dps), (9000, 0));
        assert!(!row(&back, "Ann").is_live);
        party.snapshot(62_000, &[], None);
        assert!(party.view(62_000).iter().all(|row| !row.is_live));
        assert_eq!(party.others(), 2);
    }

    #[test]
    fn frozen_dps_is_the_rate_at_the_last_sample() {
        let mut party = named();
        let mut other_party = named();
        for second in 0..=20u64 {
            party.snapshot(
                second * 1000,
                &[(MEMBER_A, second * 1000)],
                Some(OWN_MEMBER),
            );
            party.own(second * 1000, OWN_MEMBER, Some(second * 1000));
            other_party.snapshot(second * 1000, &[(MEMBER_A, second * 1000)], None);
        }
        assert_eq!(row(&party.view(20_000), "Ann").dps, 1000);
        assert_eq!(row(&party.view(20_000), "you").dps, 1000);
        let dropped = 20_000 + 10_500;
        assert_eq!(row(&party.view(dropped), "Ann").dps, 0);
        party.snapshot(dropped, &[], Some(OWN_MEMBER));
        party.own(dropped, OWN_MEMBER, None);
        other_party.disconnected(dropped);
        for view in [party.view(dropped), party.view(dropped + 60_000)] {
            for name in ["Ann", "you"] {
                let row = row(&view, name);
                assert!(!row.is_live, "{name}");
                assert!((990..=1010).contains(&row.dps), "{name} {}", row.dps);
            }
        }
        let row = &other_party.view(dropped + 60_000)[0];
        assert!(!row.is_live);
        assert!((990..=1010).contains(&row.dps), "{}", row.dps);
    }

    #[test]
    fn names_stay_on_rows_after_the_player_leaves() {
        let mut party = Party::default();
        party.set_names(names(&[(MEMBER_A, "Alice"), (MEMBER_B, "Bob")]));
        party.snapshot(0, &[(MEMBER_A, 10)], None);
        party.set_names(names(&[(MEMBER_B, "Bob")]));
        assert_eq!(party.view(0)[0].name, "Alice");
        party.snapshot(1000, &[], None);
        party.set_names(Vec::new());
        assert_eq!(party.view(1000)[0].name, "Alice");
        party.snapshot(2000, &[(MEMBER_B, 5)], None);
        let view = party.view(2000);
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].name, "Alice");
        party.clear();
        party.snapshot(3000, &[(MEMBER_A, 7)], None);
        assert_eq!(party.view(3000).len(), 0);
        party.set_names(names(&[(MEMBER_A, "Alice")]));
        party.set_names(Vec::new());
        assert_eq!(party.view(3000)[0].name, "Alice");
        party.reset_room();
        party.snapshot(4000, &[(MEMBER_A, 1)], None);
        assert_eq!(party.view(4000).len(), 0);
    }

    #[test]
    fn a_full_table_evicts_the_row_that_froze_first() {
        let mut party = Party::default();
        let id = |index: u64| -> Member { (index + 100).to_le_bytes() };
        let all: Vec<(Member, u64)> = (0..crate::numeric::to_u64(MAX_MEMBERS))
            .map(|index| (id(index), if index == 0 { 9000 } else { 1000 }))
            .collect();

        party.snapshot(0, &all, None);
        party.snapshot(1000, &all[1..], None);
        party.snapshot(2000, &all[2..], None);
        let late: Vec<(Member, u64)> = all[2..].iter().map(|&(hash, _)| (hash, 5000)).collect();
        party.snapshot(3000, &late, None);
        let mut next = late.clone();
        next.push((id(500), 1));
        party.snapshot(4000, &next, None);
        assert_eq!(party.others(), MAX_MEMBERS);
        assert!(!party.rows.iter().any(|row| row.hash == id(0)));
        assert!(party.rows.iter().any(|row| row.hash == id(1)));
        assert!(party.rows.iter().any(|row| row.hash == id(500)));
    }

    #[test]
    fn disconnect_freezes_everyone_but_you() {
        let mut party = named();
        party.snapshot(0, &[(MEMBER_A, 10)], None);
        party.own(0, OWN_MEMBER, Some(50));
        party.disconnected(1000);
        let view = party.view(1000);
        assert!(!row(&view, "Ann").is_live);
        assert!(row(&view, "you").is_live);
    }

    #[test]
    fn clear_and_room_reset() {
        let mut party = named();
        party.snapshot(0, &[(MEMBER_A, 10), (MEMBER_B, 20)], None);
        assert_eq!(party.view(0)[0].name, "Ben");
        party.clear();
        assert_eq!(party.view(0).len(), 0);
        party.snapshot(0, &[(MEMBER_C, 5), (MEMBER_A, 7)], None);
        let view = party.view(0);
        assert_eq!(row(&view, "Ann").damage, 7);
        assert_eq!(row(&view, "Cat").damage, 5);
        party.reset_room();
        assert_eq!(party.view(0).len(), 0);
        party.snapshot(0, &[(MEMBER_C, 5)], None);
        assert_eq!(party.view(0).len(), 0);
        party.set_names(names(&[(MEMBER_C, "Cat")]));
        assert_eq!(party.view(0)[0].name, "Cat");
    }

    #[test]
    fn only_players_in_the_roster_are_shown() {
        let mut party = Party::default();
        party.set_names(names(&[(MEMBER_B, "Be\u{430}r (Hands)")]));
        party.snapshot(0, &[(MEMBER_A, 3), (MEMBER_B, 2), (MEMBER_C, 1)], None);
        party.own(0, OWN_MEMBER, Some(2));
        let view = party.view(0);
        assert_eq!(
            view.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(),
            ["you", "Be\u{430}r (Hands)"]
        );
        assert_eq!(view[0].share, Some(50));
        assert_eq!(view[1].share, Some(50));
        party.snapshot(1000, &[(MEMBER_C, 100), (MEMBER_A, 3)], None);
        party.set_names(names(&[(MEMBER_C, "Carol")]));
        let view = party.view(1000);
        assert_eq!(
            view.iter()
                .map(|row| (row.name.as_str(), row.damage))
                .collect::<Vec<_>>(),
            [("Carol", 100), ("you", 2), ("Be\u{430}r (Hands)", 2)]
        );
        assert_eq!(view[0].share, Some(96));
        assert!(!view.iter().any(|row| row.damage == 3));
    }

    #[test]
    fn own_row_from_local_numbers_and_self_filtered_from_snapshot() {
        let mut party = named();
        party.snapshot(
            0,
            &[(OWN_MEMBER, 999_999), (MEMBER_A, 300)],
            Some(OWN_MEMBER),
        );
        assert_eq!(party.others(), 1);
        party.own(0, OWN_MEMBER, None);
        assert!(party.view(0).iter().all(|row| !row.is_local_player));
        party.own(0, OWN_MEMBER, Some(0));
        party.own(1000, OWN_MEMBER, Some(700));
        let view = party.view(1000);
        assert_eq!(view[0].name, "you");
        assert!(view[0].is_local_player);
        assert_eq!((view[0].damage, view[0].dps), (700, 700));
        assert_eq!(view[0].share, Some(70));
        assert_eq!(view[1].share, Some(30));
        party.own(2000, OWN_MEMBER, None);
        let view = party.view(30_000);
        assert_eq!(
            (view[0].damage, view[0].dps, view[0].is_live),
            (700, 700, false)
        );
        party.own(2500, OWN_MEMBER, None);
        assert_eq!(party.view(40_000)[0].dps, 700);
        party.own(3000, [8; 8], Some(5));
        let view = party.view(3000);
        assert_eq!(view.iter().filter(|row| row.is_local_player).count(), 1);
        assert_eq!(row(&view, "you").damage, 5);
    }

    #[test]
    fn shares_round_and_handle_zero_total() {
        let mut party = named();
        party.snapshot(0, &[(MEMBER_A, 0), (MEMBER_B, 0)], None);
        assert!(party.view(0).iter().all(|row| row.share.is_none()));
        party.snapshot(0, &[(MEMBER_A, 1), (MEMBER_B, 2)], None);
        let view = party.view(0);
        assert_eq!(view[0].share, Some(67));
        assert_eq!(view[1].share, Some(33));
        party.snapshot(0, &[(MEMBER_A, 1 << 40), (MEMBER_B, 1 << 40)], None);
        assert_eq!(party.view(0)[0].share, Some(50));
    }

    #[test]
    fn rows_stay_bounded() {
        let mut party = Party::default();
        party.own(0, OWN_MEMBER, Some(1));
        let hash = |seed: u64| -> Member { seed.to_le_bytes() };
        for round in 0..10u64 {
            let members: Vec<(Member, u64)> = (0..crate::numeric::to_u64(MAX_MEMBERS))
                .map(|index| (hash(round * 100 + index), index))
                .collect();
            party.snapshot(round * 1000, &members, Some(OWN_MEMBER));
            assert!(party.others() <= MAX_MEMBERS);
        }
        party.set_names(
            (0..crate::numeric::to_u64(MAX_MEMBERS))
                .map(|index| (hash(900 + index), format!("P{index}")))
                .collect(),
        );
        let view = party.view(10_000);
        assert_eq!(view.len(), MAX_MEMBERS);
        assert!(view.iter().any(|row| row.is_local_player));
        for index in 0..2000u64 {
            party.snapshot(index, &[(index.to_le_bytes(), 1)], None);
            let _ = party.view(index);
        }
        assert!(party.others() <= MAX_MEMBERS);
        assert!(
            party
                .rows
                .iter()
                .all(|row| row.samples.len() <= MAX_SAMPLES)
        );
    }

    #[test]
    fn rows_carry_life_and_keep_it_when_frozen() {
        let mut party = named();
        party.apply_snapshot(
            0,
            &[(
                MEMBER_A,
                Totals {
                    life: 2,
                    ..dealt(10)
                },
            )],
            None,
        );
        party.set_own(
            0,
            OWN_MEMBER,
            Some(Totals {
                life: 3,
                ..dealt(5)
            }),
        );
        let view = party.view(0);
        assert_eq!((row(&view, "Ann").life, row(&view, "you").life), (2, 3));
        party.snapshot(1000, &[], None);
        assert_eq!(row(&party.view(1000), "Ann").life, 2);
        party.snapshot(2000, &[(MEMBER_A, 12)], None);
        assert_eq!(row(&party.view(2000), "Ann").life, 0);
    }

    #[test]
    fn rows_propagate_v3_boss_metrics_and_flags() {
        let mut party = named();
        let totals = Totals {
            dealt: 1000,
            taken: 50,
            life: 1,
            boss_strike: 700,
            boss_non_strike: 200,
            max_dealt: 88,
            flags: 0x0B,
            class_id: 3,
        };
        party.apply_snapshot(0, &[(MEMBER_A, totals)], None);
        party.set_own(0, OWN_MEMBER, Some(totals));
        let view = party.view(0);
        for name in ["Ann", "you"] {
            let member = row(&view, name);
            assert_eq!(member.boss_strike, 700);
            assert_eq!(member.boss_non_strike, 200);
            assert_eq!(member.max_dealt, 88);
            assert_eq!(member.flags, 0x0B);
            assert_eq!(member.class_id, 3);
        }
    }
}
