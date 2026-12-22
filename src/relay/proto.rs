use super::sha256::sha256;
use crate::game::state::{MAX_MARKS, Mark, Summary};

pub(crate) type Room = [u8; 16];
pub(crate) type Member = [u8; 8];
pub(crate) type Claim = [u8; 16];

pub(crate) const JOIN: u8 = 0x01;
pub(crate) const DAMAGE: u8 = 0x02;
pub(crate) const SNAPSHOT: u8 = 0x03;
pub(crate) const END: u8 = 0x04;
pub(crate) const DAMAGE2: u8 = 0x05;
pub(crate) const SNAPSHOT2: u8 = 0x06;
pub(crate) const DAMAGE3: u8 = 0x09;
pub(crate) const SNAPSHOT3: u8 = 0x0A;
pub(crate) const JOIN_LEN: usize = 41;
pub(crate) const DAMAGE_LEN: usize = 17;
pub(crate) const DAMAGE2_LEN: usize = 18;
pub(crate) const DAMAGE3_LEN: usize = 39;
pub(crate) const SNAPSHOT_ENTRY: usize = 24;
pub(crate) const SNAPSHOT2_ENTRY: usize = 25;
pub(crate) const SNAPSHOT3_ENTRY: usize = 46;
pub(crate) const MAX_MEMBERS: usize = 82;
pub(crate) const MAX_SNAPSHOT_LEN: usize = 1 + SNAPSHOT2_ENTRY * MAX_MEMBERS;
pub(crate) const MAX_SNAPSHOT3_LEN: usize = 1 + SNAPSHOT3_ENTRY * MAX_MEMBERS;
pub(crate) const MAX_DAMAGE: u64 = 1 << 40;
pub(crate) const MAX_LIFE: u8 = 3;
pub(crate) const FLAG_HAS_BOSS_TOTALS: u8 = 0x01;
pub(crate) const FLAG_IS_KILL: u8 = 0x02;
pub(crate) const FLAG_IS_LOST: u8 = 0x04;
pub(crate) const FLAG_SPECTATING: u8 = 0x08;
pub(crate) const BOSS_END_FLAGS: u8 = FLAG_HAS_BOSS_TOTALS | FLAG_IS_LOST;
pub(crate) const RUN: u8 = 0x07;
pub(crate) const RUNS: u8 = 0x08;
pub(crate) const RELEASE: u8 = 0x0B;
pub(crate) const MAX_TAG_LEN: usize = 32;
pub(crate) const RUN_VERSION: u8 = 1;
pub(crate) const MAX_NAME: usize = 64;
pub(crate) const MAX_RUN_LEN: usize = 7 + MAX_MARKS * (10 + MAX_NAME);
pub(crate) const MAX_AGE: u32 = 86_400;
const fn max_usize(left: usize, right: usize) -> usize {
    if left > right { left } else { right }
}
pub(crate) const MAX_RECEIVE: usize = max_usize(MAX_SNAPSHOT3_LEN, 5 + MAX_RUN_LEN);
const _: () = {
    assert!(MAX_RECEIVE >= MAX_SNAPSHOT3_LEN);
    assert!(MAX_RECEIVE >= 5 + MAX_RUN_LEN);
};
const BOSS: u8 = 1;
const KILLED: u8 = 2;
const LOST: u8 = 4;
const OPEN: u8 = 8;

pub(crate) fn encode_run(summary: &Summary, now: u64) -> Vec<u8> {
    let age = |timestamp: u64| {
        crate::numeric::to_u32(now.saturating_sub(timestamp).min(u64::from(MAX_AGE))).to_le_bytes()
    };
    let marks: Vec<&Mark> = summary
        .marks
        .iter()
        .filter(|mark| (1..=MAX_NAME).contains(&mark.name.len()))
        .take(MAX_MARKS)
        .collect();
    let mut out = Vec::with_capacity(MAX_RUN_LEN);
    out.push(RUN_VERSION);
    out.extend_from_slice(&age(summary.start));
    out.push(
        summary
            .stages
            .and_then(|stages| u8::try_from(stages).ok())
            .unwrap_or(0),
    );
    out.push(crate::numeric::to_u8(marks.len()));
    for mark in marks {
        let flags = (u8::from(mark.is_boss) * BOSS)
            | (u8::from(mark.is_killed) * KILLED)
            | (u8::from(mark.is_lost) * LOST)
            | (u8::from(mark.end.is_none()) * OPEN);
        out.push(flags);
        out.extend_from_slice(&age(mark.start));
        if let Some(end) = mark.end {
            out.extend_from_slice(&age(end.max(mark.start)));
        }
        out.push(crate::numeric::to_u8(mark.name.len()));
        out.extend_from_slice(mark.name.as_bytes());
    }
    out
}

pub(crate) fn decode_run(bytes: &[u8], base: u64) -> Option<Summary> {
    fn take<'buf>(bytes: &mut &'buf [u8], count: usize) -> Option<&'buf [u8]> {
        let (head, rest) = bytes.split_at_checked(count)?;
        *bytes = rest;
        Some(head)
    }
    fn age(bytes: &mut &[u8]) -> Option<u32> {
        let seconds_ago = u32::from_le_bytes(take(bytes, 4)?.try_into().ok()?);
        (seconds_ago <= MAX_AGE).then_some(seconds_ago)
    }
    let mut bytes = bytes;
    if bytes.len() > MAX_RUN_LEN || take(&mut bytes, 1)? != [RUN_VERSION] {
        return None;
    }
    let to_timestamp = |seconds_ago: u32| base.saturating_sub(u64::from(seconds_ago));
    let run_age = age(&mut bytes)?;
    let stages = take(&mut bytes, 1)?[0];
    let count = crate::numeric::to_usize(take(&mut bytes, 1)?[0]);
    if count > MAX_MARKS {
        return None;
    }
    let mut marks = Vec::with_capacity(count);
    let mut previous = run_age;
    for _ in 0..count {
        let flags = take(&mut bytes, 1)?[0];
        if flags & !(BOSS | KILLED | LOST | OPEN) != 0 {
            return None;
        }
        let start = age(&mut bytes)?;
        let end = match flags & OPEN {
            0 => Some(age(&mut bytes)?),
            _ => None,
        };
        if start > previous || end.is_some_and(|end_age| end_age > start) {
            return None;
        }
        previous = start;
        let len = crate::numeric::to_usize(take(&mut bytes, 1)?[0]);
        let name = std::str::from_utf8(take(&mut bytes, len)?).ok()?;
        if name.is_empty() || name.chars().any(char::is_control) {
            return None;
        }
        let is_boss = flags & BOSS != 0;
        marks.push(Mark {
            is_boss,
            name: name.to_string(),
            start: to_timestamp(start),
            end: end.map(to_timestamp),
            is_killed: is_boss && flags & KILLED != 0,
            is_lost: is_boss && flags & LOST != 0,
        });
    }
    bytes.is_empty().then_some(Summary {
        start: to_timestamp(run_age),
        stages: (stages > 0).then_some(u32::from(stages)),
        marks,
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Totals {
    pub dealt: u64,
    pub taken: u64,
    pub life: u8,
    pub boss_strike: u64,
    pub boss_non_strike: u64,
    pub max_dealt: u32,
    pub flags: u8,
    pub class_id: u8,
}

impl From<(u64, u64)> for Totals {
    fn from((dealt, taken): (u64, u64)) -> Totals {
        Totals {
            dealt,
            taken,
            ..Totals::default()
        }
    }
}

impl Totals {
    pub(crate) fn capped(self) -> Totals {
        Totals {
            dealt: self.dealt.min(MAX_DAMAGE),
            taken: self.taken.min(MAX_DAMAGE),
            life: self.life.min(MAX_LIFE),
            boss_strike: self.boss_strike.min(MAX_DAMAGE),
            boss_non_strike: self.boss_non_strike.min(MAX_DAMAGE),
            max_dealt: self.max_dealt,
            flags: self.flags & 0x0F,
            class_id: self.class_id & 0x0F,
        }
    }

    fn has_v3_fields(self) -> bool {
        self.boss_strike != 0
            || self.boss_non_strike != 0
            || self.max_dealt != 0
            || self.flags != 0
            || self.class_id != 0
    }

    fn meta_byte(self) -> u8 {
        (self.flags & 0x0F) | ((self.class_id & 0x0F) << 4)
    }

    fn write(self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.dealt.to_le_bytes());
        out.extend_from_slice(&self.taken.to_le_bytes());
    }

    fn write_v3(self, out: &mut Vec<u8>) {
        self.write(out);
        out.push(self.life);
        out.extend_from_slice(&self.boss_strike.to_le_bytes());
        out.extend_from_slice(&self.boss_non_strike.to_le_bytes());
        out.extend_from_slice(&self.max_dealt.to_le_bytes());
        out.push(self.meta_byte());
    }

    fn read(bytes: &[u8]) -> Option<Totals> {
        let totals = Totals {
            dealt: u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?),
            taken: u64::from_le_bytes(bytes.get(8..16)?.try_into().ok()?),
            ..Totals::default()
        };
        (totals.dealt <= MAX_DAMAGE && totals.taken <= MAX_DAMAGE).then_some(totals)
    }

    fn read_v3(bytes: &[u8]) -> Option<Totals> {
        let base = Totals::read(bytes.get(..16)?)?;
        let life = *bytes.get(16)?;
        if life > MAX_LIFE {
            return None;
        }
        let boss_strike = u64::from_le_bytes(bytes.get(17..25)?.try_into().ok()?);
        let boss_non_strike = u64::from_le_bytes(bytes.get(25..33)?.try_into().ok()?);
        let max_dealt = u32::from_le_bytes(bytes.get(33..37)?.try_into().ok()?);
        let meta = *bytes.get(37)?;
        (boss_strike <= MAX_DAMAGE && boss_non_strike <= MAX_DAMAGE).then_some(Totals {
            life,
            boss_strike,
            boss_non_strike,
            max_dealt,
            flags: meta & 0x0F,
            class_id: (meta >> 4) & 0x0F,
            ..base
        })
    }
}

pub(crate) fn room_hash(location: &str) -> Room {
    let digest = sha256(&[b"ehud-room-v1\0", location.as_bytes()]);
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest[..16]);
    out
}

pub(crate) fn member_hash(location: &str, user_id: &str) -> Member {
    let digest = sha256(&[
        b"ehud-member-v1\0",
        location.as_bytes(),
        b"\0",
        user_id.as_bytes(),
    ]);
    let mut out = [0u8; 8];
    out.copy_from_slice(&digest[..8]);
    out
}

pub(crate) fn claim_hash(key: &[u8; 32], location: &str) -> Claim {
    let digest = sha256(&[b"ehud-claim-v1\0", key, location.as_bytes()]);
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest[..16]);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Join {
        room: Room,
        member: Member,
        claim: Claim,
    },
    Damage(Totals),
    Damage3(Totals),
    End,
    Snapshot(Vec<(Member, Totals)>),
    Run(Vec<u8>),
    Runs {
        held: u32,
        payload: Vec<u8>,
    },
    Release(String),
}

impl Message {
    pub(crate) fn encode(&self) -> Vec<u8> {
        match self {
            Message::Join {
                room,
                member,
                claim,
            } => {
                let mut out = Vec::with_capacity(JOIN_LEN);
                out.push(JOIN);
                out.extend_from_slice(room);
                out.extend_from_slice(member);
                out.extend_from_slice(claim);
                out
            }
            Message::Damage(totals) => {
                let mut out = Vec::with_capacity(DAMAGE2_LEN);
                out.push(DAMAGE2);
                totals.write(&mut out);
                out.push(totals.life);
                out
            }
            Message::Damage3(totals) => {
                let mut out = Vec::with_capacity(DAMAGE3_LEN);
                out.push(DAMAGE3);
                totals.write_v3(&mut out);
                out
            }
            Message::End => vec![END],
            Message::Run(payload) => [&[RUN][..], payload].concat(),
            Message::Runs { held, payload } => [&[RUNS][..], &held.to_le_bytes(), payload].concat(),
            Message::Release(tag) => [&[RELEASE][..], tag.as_bytes()].concat(),
            Message::Snapshot(entries) => {
                if entries.iter().any(|(_, totals)| totals.has_v3_fields()) {
                    let mut out = Vec::with_capacity(1 + SNAPSHOT3_ENTRY * entries.len());
                    out.push(SNAPSHOT3);
                    for (entry_member, totals) in entries {
                        out.extend_from_slice(entry_member);
                        totals.write_v3(&mut out);
                    }
                    out
                } else {
                    let has_life = entries.iter().any(|(_, totals)| totals.life != 0);
                    let mut out = Vec::with_capacity(1 + SNAPSHOT2_ENTRY * entries.len());
                    out.push(if has_life { SNAPSHOT2 } else { SNAPSHOT });
                    for (entry_member, totals) in entries {
                        out.extend_from_slice(entry_member);
                        totals.write(&mut out);
                        if has_life {
                            out.push(totals.life);
                        }
                    }
                    out
                }
            }
        }
    }

    pub(crate) fn decode(bytes: &[u8]) -> Option<Message> {
        let (&kind, rest) = bytes.split_first()?;
        match kind {
            JOIN if bytes.len() == JOIN_LEN => Some(Message::Join {
                room: rest[..16].try_into().ok()?,
                member: rest[16..24].try_into().ok()?,
                claim: rest[24..].try_into().ok()?,
            }),
            END if rest.is_empty() => Some(Message::End),
            RUN if rest.is_empty() || decode_run(rest, u64::MAX).is_some() => {
                Some(Message::Run(rest.to_vec()))
            }
            RUNS if rest.len() > 4 => {
                let held = u32::from_le_bytes(rest[..4].try_into().ok()?);
                let payload = &rest[4..];
                (held <= MAX_AGE && decode_run(payload, u64::MAX).is_some()).then(|| {
                    Message::Runs {
                        held,
                        payload: payload.to_vec(),
                    }
                })
            }
            RELEASE
                if (1..=MAX_TAG_LEN).contains(&rest.len())
                    && rest.iter().all(u8::is_ascii_graphic) =>
            {
                String::from_utf8(rest.to_vec()).ok().map(Message::Release)
            }
            DAMAGE if bytes.len() == DAMAGE_LEN => Totals::read(rest).map(Message::Damage),
            DAMAGE2 if bytes.len() == DAMAGE2_LEN => {
                let life = rest[16];
                let totals = Totals::read(rest)?;
                (life <= MAX_LIFE).then_some(Message::Damage(Totals { life, ..totals }))
            }
            DAMAGE3 if bytes.len() == DAMAGE3_LEN => Totals::read_v3(rest).map(Message::Damage3),
            SNAPSHOT
                if rest.len() % SNAPSHOT_ENTRY == 0
                    && bytes.len() <= 1 + SNAPSHOT_ENTRY * MAX_MEMBERS =>
            {
                let mut entries = Vec::with_capacity(rest.len() / SNAPSHOT_ENTRY);
                for chunk in rest.as_chunks::<SNAPSHOT_ENTRY>().0 {
                    entries.push((chunk[..8].try_into().ok()?, Totals::read(&chunk[8..])?));
                }
                Some(Message::Snapshot(entries))
            }
            SNAPSHOT2 if rest.len() % SNAPSHOT2_ENTRY == 0 && bytes.len() <= MAX_SNAPSHOT_LEN => {
                let mut entries = Vec::with_capacity(rest.len() / SNAPSHOT2_ENTRY);
                for chunk in rest.as_chunks::<SNAPSHOT2_ENTRY>().0 {
                    let life = chunk[24].min(MAX_LIFE);
                    let totals = Totals::read(&chunk[8..24])?;
                    entries.push((chunk[..8].try_into().ok()?, Totals { life, ..totals }));
                }
                Some(Message::Snapshot(entries))
            }
            SNAPSHOT3 if rest.len() % SNAPSHOT3_ENTRY == 0 && bytes.len() <= MAX_SNAPSHOT3_LEN => {
                let mut entries = Vec::with_capacity(rest.len() / SNAPSHOT3_ENTRY);
                for chunk in rest.as_chunks::<SNAPSHOT3_ENTRY>().0 {
                    entries.push((chunk[..8].try_into().ok()?, Totals::read_v3(&chunk[8..])?));
                }
                Some(Message::Snapshot(entries))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::relay::sha256::hex;

    pub(crate) const LOCATION: &str = "wrld_00000000-0000-0000-0000-000000000000:12345~region(us)";
    pub(crate) const USER_ID: &str = "usr_00000000-0000-0000-0000-000000000000";
    const ROOM_HEX: &str = "6e35fa9ce4780b2a38a74e3b8d9ce66b";
    const MEMBER_HEX: &str = "6a59070463d1200d";
    const KEY: [u8; 32] = [0x42; 32];

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn cross_check_hashes() {
        assert_eq!(hex(&room_hash(LOCATION)), ROOM_HEX);
        assert_eq!(hex(&member_hash(LOCATION, USER_ID)), MEMBER_HEX);
        assert_ne!(room_hash(LOCATION), room_hash(&format!("{LOCATION} ")));
        assert_ne!(
            member_hash(LOCATION, USER_ID),
            member_hash(LOCATION, "usr_1")
        );
        assert_ne!(
            member_hash(LOCATION, USER_ID)[..],
            room_hash(&format!("{LOCATION}\0{USER_ID}"))[..8]
        );
    }

    #[test]
    fn claim_depends_on_key_and_location() {
        let mut input = b"ehud-claim-v1\0".to_vec();
        input.extend_from_slice(&KEY);
        input.extend_from_slice(LOCATION.as_bytes());
        assert_eq!(
            claim_hash(&KEY, LOCATION)[..],
            crate::relay::sha256::sha256(&[&input])[..16]
        );
        assert_ne!(
            claim_hash(&KEY, LOCATION),
            claim_hash(&[0x43; 32], LOCATION)
        );
        assert_ne!(
            claim_hash(&KEY, LOCATION),
            claim_hash(&KEY, &format!("{LOCATION} "))
        );
        assert_ne!(claim_hash(&KEY, LOCATION), room_hash(LOCATION));
    }

    #[test]
    fn join_fixture() {
        let message = Message::Join {
            room: room_hash(LOCATION),
            member: member_hash(LOCATION, USER_ID),
            claim: [0xC3; 16],
        };
        let bytes = message.encode();
        assert_eq!(
            hex(&bytes),
            "016e35fa9ce4780b2a38a74e3b8d9ce66b6a59070463d1200dc3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3"
        );
        assert_eq!(bytes.len(), JOIN_LEN);
        assert_eq!(Message::decode(&bytes), Some(message));
    }

    fn totals(dealt: u64, taken: u64) -> Totals {
        Totals::from((dealt, taken))
    }

    fn totals_with_life(dealt: u64, taken: u64, life: u8) -> Totals {
        Totals {
            life,
            ..totals(dealt, taken)
        }
    }

    #[test]
    fn damage_fixture() {
        let fixture = "0215cd5b07000000002a00000000000000";
        assert_eq!(
            hex(&Message::Damage(totals_with_life(123_456_789, 42, 2)).encode()),
            "0515cd5b07000000002a0000000000000002"
        );
        assert_eq!(
            hex(&Message::Damage(totals(0, 0)).encode()),
            "050000000000000000".to_string() + "000000000000000000"
        );
        assert_eq!(
            hex(&Message::Damage(totals(MAX_DAMAGE, MAX_DAMAGE)).encode()),
            "050000000000010000".to_string() + "000000000001000000"
        );
        assert_eq!(
            Message::decode(&unhex(fixture)),
            Some(Message::Damage(totals(123_456_789, 42)))
        );
        let second_damage = Message::Damage(totals_with_life(9, 8, 3));
        assert_eq!(
            Message::decode(&second_damage.encode()),
            Some(second_damage)
        );
        let mut bad = Message::Damage(totals_with_life(9, 8, 3)).encode();
        bad[17] = MAX_LIFE + 1;
        assert_eq!(Message::decode(&bad), None);
        assert_eq!(totals_with_life(1, 1, 200).capped().life, MAX_LIFE);
        let over = "020100000000010000".to_string() + "0000000000000000";
        assert_eq!(Message::decode(&unhex(&over)), None);
        let over = "020000000000000000".to_string() + "0100000000010000";
        assert_eq!(Message::decode(&unhex(&over)), None);
        assert_eq!(Message::decode(&unhex("0215cd5b0700000000")), None);
    }

    #[test]
    fn capped_clamps_both_totals() {
        assert_eq!(totals(u64::MAX, 5).capped(), totals(MAX_DAMAGE, 5));
        assert_eq!(totals(5, u64::MAX).capped(), totals(5, MAX_DAMAGE));
    }

    #[test]
    fn end_fixture() {
        assert_eq!(hex(&Message::End.encode()), "04");
        assert_eq!(Message::decode(&[END]), Some(Message::End));
        assert_eq!(Message::decode(&[END, 0]), None);
    }

    #[test]
    fn snapshot_fixture() {
        let own_member = member_hash(LOCATION, USER_ID);
        let other: Member = [0, 1, 2, 3, 4, 5, 6, 7];
        let message = Message::Snapshot(vec![
            (own_member, totals(4242, 7)),
            (other, totals(MAX_DAMAGE, 0)),
        ]);
        let want = [
            "03",
            "6a59070463d1200d",
            "9210000000000000",
            "0700000000000000",
            "0001020304050607",
            "0000000000010000",
            "0000000000000000",
        ]
        .concat();
        assert_eq!(hex(&message.encode()), want);
        assert_eq!(Message::decode(&unhex(&want)), Some(message));
        assert_eq!(
            Message::decode(&[SNAPSHOT]),
            Some(Message::Snapshot(Vec::new()))
        );
        assert_eq!(hex(&Message::Snapshot(Vec::new()).encode()), "03");
        let full = Message::Snapshot(
            (0..crate::numeric::to_u8(MAX_MEMBERS))
                .map(|index| ([index; 8], totals(u64::from(index), 1)))
                .collect(),
        );
        let bytes = full.encode();
        assert_eq!(bytes.len(), 1969);
        assert_eq!(Message::decode(&bytes), Some(full));
        let mut over = bytes;
        over.extend_from_slice(&[9; SNAPSHOT_ENTRY]);
        assert_eq!(Message::decode(&over), None);
        let mut big = unhex(&want);
        big[14] = 0x01;
        assert_eq!(Message::decode(&big), None);
        let mut big = unhex(&want);
        big[22] = 0x01;
        assert_eq!(Message::decode(&big), None);
    }

    #[test]
    fn snapshot_v2_carries_life() {
        let own_member = member_hash(LOCATION, USER_ID);
        let message = Message::Snapshot(vec![
            (own_member, totals_with_life(4242, 7, 2)),
            ([1; 8], totals(5, 0)),
        ]);
        let want = [
            "06",
            "6a59070463d1200d",
            "9210000000000000",
            "0700000000000000",
            "02",
            "0101010101010101",
            "0500000000000000",
            "0000000000000000",
            "00",
        ]
        .concat();
        assert_eq!(hex(&message.encode()), want);
        assert_eq!(Message::decode(&unhex(&want)), Some(message));
        assert_eq!(
            Message::decode(&[SNAPSHOT2]),
            Some(Message::Snapshot(Vec::new()))
        );
        let mut odd = unhex(&want);
        odd[25] = 0xff;
        let Some(Message::Snapshot(entries)) = Message::decode(&odd) else {
            panic!("snap2 with an unknown life should still decode");
        };
        assert_eq!(entries[0].1.life, MAX_LIFE);
        let full = Message::Snapshot(
            (0..crate::numeric::to_u8(MAX_MEMBERS))
                .map(|index| ([index; 8], totals_with_life(u64::from(index), 1, 1)))
                .collect(),
        );
        let bytes = full.encode();
        assert_eq!(bytes.len(), MAX_SNAPSHOT_LEN);
        assert_eq!(bytes.len(), 2051);
        assert_eq!(Message::decode(&bytes), Some(full));
        let mut over = bytes;
        over.extend_from_slice(&[0; SNAPSHOT2_ENTRY]);
        assert_eq!(Message::decode(&over), None);
        let mut long_old = vec![SNAPSHOT];
        long_old.resize(1 + SNAPSHOT_ENTRY * (MAX_MEMBERS + 1), 0);
        assert_eq!(Message::decode(&long_old), None);
    }

    #[test]
    fn every_wrong_length_is_rejected() {
        let join = Message::Join {
            room: [7; 16],
            member: [9; 8],
            claim: [5; 16],
        }
        .encode();
        for len in 1..1400 {
            let mut bytes = join.clone();
            bytes.resize(len, 0);
            assert_eq!(
                Message::decode(&bytes).is_some(),
                len == JOIN_LEN,
                "join {len}"
            );
            let mut damage_bytes = Message::Damage(totals(5, 1)).encode();
            damage_bytes.resize(len, 0);
            assert_eq!(
                Message::decode(&damage_bytes).is_some(),
                len == DAMAGE2_LEN,
                "dmg2 {len}"
            );
            damage_bytes[0] = DAMAGE;
            assert_eq!(
                Message::decode(&damage_bytes).is_some(),
                len == DAMAGE_LEN,
                "dmg {len}"
            );
            let mut end_bytes = Message::End.encode();
            end_bytes.resize(len, 0);
            assert_eq!(Message::decode(&end_bytes).is_some(), len == 1, "end {len}");
            let mut snapshot_bytes = vec![SNAPSHOT];
            snapshot_bytes.resize(len, 0);
            let is_valid = len >= 1 && (len - 1) % SNAPSHOT_ENTRY == 0 && len <= 1969;
            assert_eq!(
                Message::decode(&snapshot_bytes).is_some(),
                is_valid,
                "snap {len}"
            );
            snapshot_bytes[0] = SNAPSHOT2;
            let is_valid = len >= 1 && (len - 1) % SNAPSHOT2_ENTRY == 0 && len <= MAX_SNAPSHOT_LEN;
            assert_eq!(
                Message::decode(&snapshot_bytes).is_some(),
                is_valid,
                "snap2 {len}"
            );
        }
        assert_eq!(Message::decode(&[]), None);
        for kind in [0x00, 0x0b, 0x7f, 0xff] {
            assert_eq!(Message::decode(&[kind]), None);
            assert_eq!(Message::decode(&[kind; 9]), None);
            assert_eq!(Message::decode(&[kind; 17]), None);
            assert_eq!(Message::decode(&[kind; 25]), None);
            assert_eq!(Message::decode(&[kind; 41]), None);
        }
    }

    pub(crate) fn sample() -> Summary {
        let mark = |boss, name: &str, start, end, killed| Mark {
            is_boss: boss,
            name: name.into(),
            start,
            end,
            is_killed: killed,
            is_lost: false,
        };
        Summary {
            start: 1000,
            stages: Some(3),
            marks: vec![
                mark(false, "Stage_Hallow", 1010, Some(1300), false),
                mark(true, "Nan(Clone)", 1100, Some(1250), true),
                mark(false, "Stage_GMBigcity", 1400, None, false),
            ],
        }
    }

    pub(crate) const RUN_FIXTURE: &str = "01f40100000303        00ea010000c8000000        0c53746167655f48616c6c6f77        0390010000fa000000        0a4e616e28436c6f6e6529        0864000000        0f53746167655f474d42696763697479";

    #[test]
    fn run_fixture() {
        let fixture = unhex(&RUN_FIXTURE.split_whitespace().collect::<String>());
        assert_eq!(encode_run(&sample(), 1500), fixture);
        assert_eq!(decode_run(&fixture, 1500), Some(sample()));
        let mut moved = sample();
        moved.start += 20;
        for mark in &mut moved.marks {
            mark.start += 20;
            mark.end = mark.end.map(|end| end + 20);
        }
        assert_eq!(decode_run(&fixture, 1520), Some(moved));
    }

    #[test]
    fn run_stage_count_is_optional() {
        let mut summary = sample();
        summary.stages = None;
        let bytes = encode_run(&summary, 1500);
        assert_eq!(bytes[5], 0);
        assert_eq!(decode_run(&bytes, 1500), Some(summary.clone()));
        summary.stages = Some(300);
        assert_eq!(encode_run(&summary, 1500)[5], 0);
    }

    #[test]
    fn damage_v3_and_snapshot_v3_round_trip_and_bounds() {
        let rich = Totals {
            dealt: 123_456_789,
            taken: 42,
            life: 2,
            boss_strike: 98_000,
            boss_non_strike: 4_321,
            max_dealt: 999,
            flags: FLAG_HAS_BOSS_TOTALS | FLAG_IS_KILL | FLAG_SPECTATING,
            class_id: 3,
        };
        let encoded = Message::Damage3(rich).encode();
        assert_eq!(encoded.len(), DAMAGE3_LEN);
        assert_eq!(encoded[0], DAMAGE3);
        assert_eq!(encoded[38], (3 << 4) | 0x0B);
        assert_eq!(Message::decode(&encoded), Some(Message::Damage3(rich)));

        let mut bad_life = encoded.clone();
        bad_life[17] = MAX_LIFE + 1;
        assert_eq!(Message::decode(&bad_life), None);
        let mut short = encoded.clone();
        short.pop();
        assert_eq!(Message::decode(&short), None);
        let mut long = encoded;
        long.push(0);
        assert_eq!(Message::decode(&long), None);

        let full = Message::Snapshot(
            (0..crate::numeric::to_u8(MAX_MEMBERS))
                .map(|index| {
                    (
                        [index; 8],
                        Totals {
                            dealt: u64::from(index) * 10,
                            taken: 1,
                            life: index % 4,
                            boss_strike: u64::from(index) * 5,
                            boss_non_strike: 2,
                            max_dealt: u32::from(index),
                            flags: FLAG_HAS_BOSS_TOTALS,
                            class_id: 2,
                        },
                    )
                })
                .collect(),
        );
        let snap_bytes = full.encode();
        assert_eq!(snap_bytes[0], SNAPSHOT3);
        assert_eq!(snap_bytes.len(), MAX_SNAPSHOT3_LEN);
        assert_eq!(snap_bytes.len(), 3773);
        assert!(snap_bytes.len() <= MAX_RECEIVE);
        assert_eq!(Message::decode(&snap_bytes), Some(full));

        let mut bad_snap_life = snap_bytes.clone();
        bad_snap_life[1 + 8 + 16] = MAX_LIFE + 1;
        assert_eq!(Message::decode(&bad_snap_life), None);

        let mut over = snap_bytes;
        over.extend_from_slice(&[0; SNAPSHOT3_ENTRY]);
        assert_eq!(Message::decode(&over), None);
    }

    #[test]
    fn malformed_runs_are_rejected() {
        let good = encode_run(&sample(), 1500);
        let bad = |mutate: &dyn Fn(&mut Vec<u8>)| {
            let mut bytes = good.clone();
            mutate(&mut bytes);
            decode_run(&bytes, 1500)
        };
        assert!(bad(&|_| {}).is_some());
        assert!(bad(&|bytes| bytes[0] = 2).is_none());
        assert!(bad(&|bytes| bytes.push(0)).is_none());
        assert!(
            bad(&|bytes| {
                bytes.pop();
            })
            .is_none()
        );
        assert!(bad(&|bytes| bytes[6] = 4).is_none());
        assert!(bad(&|bytes| bytes[6] = crate::numeric::to_u8(MAX_MARKS) + 1).is_none());
        assert!(bad(&|bytes| bytes[7] = 0x10).is_none());
        assert!(bad(&|bytes| bytes[8] = 0xf5).is_none());
        assert!(bad(&|bytes| bytes[13] = 2).is_none());
        assert!(bad(&|bytes| bytes[16] = 0).is_none());
        assert!(bad(&|bytes| bytes[17] = 7).is_none());
        assert!(bad(&|bytes| bytes[1..5].copy_from_slice(&(MAX_AGE + 1).to_le_bytes())).is_none());
        let long = Summary {
            marks: vec![sample().marks[0].clone(); MAX_MARKS + 5],
            ..sample()
        };
        let bytes = encode_run(&long, 1500);
        assert_eq!(crate::numeric::to_usize(bytes[6]), MAX_MARKS);
        assert!(bytes.len() <= MAX_RUN_LEN);
        assert_eq!(decode_run(&bytes, 1500).unwrap().marks.len(), MAX_MARKS);
        let named = |mark_name: &str| Summary {
            marks: vec![Mark {
                name: mark_name.into(),
                ..sample().marks[0].clone()
            }],
            ..sample()
        };
        assert_eq!(encode_run(&named(""), 1500)[6], 0);
        assert_eq!(encode_run(&named(&"x".repeat(MAX_NAME + 1)), 1500)[6], 0);
        assert!(
            decode_run(
                &encode_run(
                    &named(
                        "a
b"
                    ),
                    1500
                ),
                1500
            )
            .is_none()
        );
    }
}
