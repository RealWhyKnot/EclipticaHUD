use super::*;

#[test]
fn client_joins_sends_damage_and_reads_snaps() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let want = test_want(port, LOCATION);
    hub.sync(Some(want.clone()), None);
    let mut peer = Peer::accept(&listener);
    assert_eq!(peer.path, "/ws");
    let (opcode, join) = peer.data().unwrap();
    assert_eq!(opcode, 0x2);
    assert_eq!(join.len(), 41);
    assert_eq!(
        crate::relay::sha256::hex(&join[..25]),
        "016e35fa9ce4780b2a38a74e3b8d9ce66b6a59070463d1200d"
    );
    assert_eq!(join[25..], claim_hash(&[0x42; 32], LOCATION));
    assert_eq!(want.claim(), claim_hash(&[0x42; 32], LOCATION));
    wait_for(|| (hub.poll().link == Link::Connected).then_some(()));
    hub.sync(Some(want.clone()), Some(dealt(100)));
    let (opcode, payload) = peer.data().unwrap();
    let first = Instant::now();
    assert_eq!(
        (opcode, Message::decode(&payload)),
        (0x2, Some(Message::Damage3(dealt(100))))
    );
    hub.sync(Some(want.clone()), Some(dealt(200)));
    hub.sync(Some(want.clone()), Some(dealt(300)));
    let (_, payload) = peer.data().unwrap();
    assert_eq!(
        Message::decode(&payload),
        Some(Message::Damage3(dealt(300)))
    );
    assert!(first.elapsed() >= Duration::from_millis(850));
    let other = [7u8; 8];
    peer.send(
        0x2,
        &Message::Snapshot(vec![
            (member_hash(LOCATION, USER_ID), dealt(300)),
            (other, Totals::from((4242, 77))),
        ])
        .encode(),
    );
    let snapshots = wait_for(|| Some(hub.poll().snapshots).filter(|list| !list.is_empty()));
    assert_eq!(snapshots[0].room, room_hash(LOCATION));
    assert_eq!(snapshots[0].entries[1], (other, Totals::from((4242, 77))));
    peer.send(0x2, &[0x03]);
    let snapshots = wait_for(|| Some(hub.poll().snapshots).filter(|list| !list.is_empty()));
    assert_eq!(snapshots[0].entries.len(), 0);
    hub.sync(Some(want), None);
    let (_, payload) = peer.data().unwrap();
    assert_eq!(Message::decode(&payload), Some(Message::End));
    hub.sync(None, None);
    assert_eq!(peer.expect_close(), 1001);
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(hub.poll().link, Link::Off);
}

#[test]
fn client_reconnects_when_location_changes() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(port, LOCATION)), None);
    let mut first = Peer::accept(&listener);
    let (_, join) = first.data().unwrap();
    assert_eq!(&join[1..17], &room_hash(LOCATION));
    let other = "wrld_00000000-0000-0000-0000-000000000000:99999~region(eu)";
    hub.sync(Some(test_want(port, other)), Some(dealt(5)));
    assert_eq!(first.expect_close(), 1000);
    let mut second = Peer::accept(&listener);
    let (_, join) = second.data().unwrap();
    assert_eq!(
        Message::decode(&join),
        Some(Message::Join {
            room: room_hash(other),
            member: member_hash(other, USER_ID),
            claim: claim_hash(&[0x42; 32], other),
        })
    );
    let (_, payload) = second.data().unwrap();
    assert_eq!(Message::decode(&payload), Some(Message::Damage3(dealt(5))));
    let closed = second.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}

#[test]
fn client_closes_on_bad_frames_and_backs_off() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(port, LOCATION)), None);
    let mut first = Peer::accept(&listener);
    first.data().unwrap();
    first.send(0x1, b"hello");
    let shut = Instant::now();
    assert_eq!(first.expect_close(), 1008);
    wait_for(|| (hub.poll().link == Link::Retrying).then_some(()));
    let mut retry_peer = Peer::accept(&listener);
    let gap = shut.elapsed();
    assert!(gap >= Duration::from_millis(1900), "{gap:?}");
    assert!(gap <= Duration::from_millis(4000), "{gap:?}");
    retry_peer.data().unwrap();
    retry_peer.send(0x2, &[0x03, 1, 2]);
    assert_eq!(retry_peer.expect_close(), 1008);
    let mut second = Peer::accept(&listener);
    second.data().unwrap();
    let mut huge = vec![0x03];
    huge.resize(1 + 16 * (proto::MAX_MEMBERS + 1), 0);
    second.send(0x2, &huge);
    assert_eq!(second.expect_close(), 1008);
    let start = Instant::now();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn refused_backs_off_to_the_maximum() {
    let mut backoff = Backoff::default();
    for roll in [0, 1, 7, 15_000, 15_001, u64::MAX, random()] {
        let milliseconds = backoff.max_ms(roll);
        assert!((60_000..=75_000).contains(&milliseconds), "{milliseconds}");
    }
    backoff.reset();
    assert_eq!(backoff.next_ms(0), 2000);
    assert_eq!(backoff.max_ms(0), 60_000);
    assert_eq!(backoff.next_ms(0), 60_000);
}

#[test]
fn room_full_backs_off_to_the_maximum() {
    refused_by_server(client::ROOM_FULL, Link::Full);
}

#[test]
fn member_taken_backs_off_to_the_maximum() {
    refused_by_server(client::MEMBER_TAKEN, Link::Taken);
}

#[test]
fn no_join_once_sharing_is_off() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(port, LOCATION)), None);
    let mut peer = Peer::accept_then(&listener, || hub.sync(None, None));
    if let Some((opcode, _)) = peer.data() {
        assert_eq!(opcode, 0x8);
    }
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(hub.poll().link, Link::Off);
}

#[test]
fn quiet_socket_stays_open() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(port, LOCATION)), None);
    let mut peer = Peer::accept(&listener);
    peer.data().unwrap();
    wait_for(|| (hub.poll().link == Link::Connected).then_some(()));
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(14) {
        assert_eq!(hub.poll().link, Link::Connected);
        std::thread::sleep(Duration::from_millis(250));
    }
    peer.send(0x2, &[0x03]);
    let snapshots = wait_for(|| Some(hub.poll().snapshots).filter(|list| !list.is_empty()));
    assert_eq!(snapshots[0].entries.len(), 0);
    let closed = peer.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}

#[test]
fn shutdown_gives_up_on_a_server_that_never_answers_close() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(port, LOCATION)), None);
    let mut peer = Peer::accept(&listener);
    peer.data().unwrap();
    wait_for(|| (hub.poll().link == Link::Connected).then_some(()));
    let start = Instant::now();
    assert!(hub.shutdown(Duration::from_secs(8)));
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(1900), "{took:?}");
    assert!(took < Duration::from_secs(5), "{took:?}");
    assert_eq!(hub.poll().link, Link::Off);
    drop(peer);
}

#[test]
fn unreachable_server_retries_without_blocking_sync() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let start = Instant::now();
    hub.sync(Some(test_want(port, LOCATION)), Some(dealt(1)));
    assert!(start.elapsed() < Duration::from_millis(50));
    wait_for(|| (hub.poll().link == Link::Retrying).then_some(()));
    let start = Instant::now();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(hub.poll().link, Link::Off);
}

#[test]
fn client_downgrades_to_damage_v2_after_1008_on_damage_v3_and_receives_large_snapshot_v3() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let want = test_want(port, LOCATION);
    hub.sync(Some(want), Some(dealt(77)));
    let mut first = Peer::accept(&listener);
    first.data().unwrap();
    let (_, damage_v3_payload) = first.data().unwrap();
    assert_eq!(damage_v3_payload[0], proto::DAMAGE3);
    first.send(0x8, &1008u16.to_be_bytes());
    let _ = first.data();

    let mut second = Peer::accept(&listener);
    second.data().unwrap();
    let (_, damage_v2_payload) = second.data().unwrap();
    assert_eq!(damage_v2_payload[0], proto::DAMAGE2);
    assert_eq!(
        Message::decode(&damage_v2_payload),
        Some(Message::Damage(dealt(77)))
    );

    let full_snapshot_v3 = Message::Snapshot(
        (0..crate::numeric::to_u8(proto::MAX_MEMBERS))
            .map(|index| {
                (
                    [index; 8],
                    Totals {
                        dealt: u64::from(index) + 1,
                        boss_strike: 5,
                        class_id: 1,
                        ..Totals::default()
                    },
                )
            })
            .collect(),
    );
    second.send(0x2, &full_snapshot_v3.encode());
    let snapshots = wait_for(|| Some(hub.poll().snapshots).filter(|list| !list.is_empty()));
    assert_eq!(snapshots[0].entries.len(), proto::MAX_MEMBERS);
    assert_eq!(snapshots[0].entries[10].1.boss_strike, 5);
    assert_eq!(snapshots[0].entries[10].1.class_id, 1);

    let closed = second.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}

#[test]
fn policy_close_before_damage_v3_does_not_downgrade() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let want = test_want(port, LOCATION);
    hub.sync(Some(want.clone()), None);
    let mut first = Peer::accept(&listener);
    first.data().unwrap();
    wait_for(|| (hub.poll().link == Link::Connected).then_some(()));
    first.send(0x8, &1008u16.to_be_bytes());
    let _ = first.data();
    hub.sync(Some(want), Some(dealt(42)));
    let mut second = Peer::accept(&listener);
    second.data().unwrap();
    let (_, payload) = second.data().unwrap();
    assert_eq!(payload[0], proto::DAMAGE3);
    let closed = second.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}

#[test]
fn policy_close_after_snapshot_v3_does_not_downgrade() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let want = test_want(port, LOCATION);
    hub.sync(Some(want), Some(dealt(77)));
    let mut first = Peer::accept(&listener);
    first.data().unwrap();
    let (_, damage_v3_payload) = first.data().unwrap();
    assert_eq!(damage_v3_payload[0], proto::DAMAGE3);
    let snapshot_v3 = Message::Snapshot(vec![(
        [1; 8],
        Totals {
            boss_strike: 5,
            ..dealt(1)
        },
    )]);
    first.send(0x2, &snapshot_v3.encode());
    wait_for(|| Some(hub.poll().snapshots).filter(|list| !list.is_empty()));
    first.send(0x8, &1008u16.to_be_bytes());
    let _ = first.data();
    let mut second = Peer::accept(&listener);
    second.data().unwrap();
    let (_, payload) = second.data().unwrap();
    assert_eq!(payload[0], proto::DAMAGE3);
    let closed = second.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}

#[test]
fn policy_close_after_downgrade_backs_off_instead_of_looping() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(port, LOCATION)), Some(dealt(77)));
    let mut first = Peer::accept(&listener);
    first.data().unwrap();
    assert_eq!(first.data().unwrap().1[0], proto::DAMAGE3);
    first.send(0x8, &1008u16.to_be_bytes());
    let _ = first.data();

    let mut second = Peer::accept(&listener);
    second.data().unwrap();
    assert_eq!(second.data().unwrap().1[0], proto::DAMAGE2);
    let closed_at = Instant::now();
    second.send(0x8, &1008u16.to_be_bytes());
    let _ = second.data();
    wait_for(|| (hub.poll().link == Link::Retrying).then_some(()));
    let mut third = Peer::accept(&listener);
    assert!(closed_at.elapsed() >= Duration::from_millis(1500));
    third.data().unwrap();
    assert_eq!(third.data().unwrap().1[0], proto::DAMAGE2);
    let closed = third.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}

#[test]
fn changing_relay_url_resets_downgrade_and_saw_snapshot_v3() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let first_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let first_port = first_listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(first_port, LOCATION)), Some(dealt(77)));
    let mut first = Peer::accept(&first_listener);
    first.data().unwrap();
    assert_eq!(first.data().unwrap().1[0], proto::DAMAGE3);
    let snapshot_v3 = Message::Snapshot(vec![(
        [1; 8],
        Totals {
            boss_strike: 5,
            ..dealt(1)
        },
    )]);
    first.send(0x2, &snapshot_v3.encode());
    wait_for(|| Some(hub.poll().snapshots).filter(|list| !list.is_empty()));

    let second_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let second_port = second_listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(second_port, LOCATION)), Some(dealt(88)));
    assert_eq!(first.expect_close(), 1000);

    let mut second = Peer::accept(&second_listener);
    second.data().unwrap();
    assert_eq!(second.data().unwrap().1[0], proto::DAMAGE3);
    second.send(0x8, &1008u16.to_be_bytes());
    let _ = second.data();
    let mut third = Peer::accept(&second_listener);
    third.data().unwrap();
    assert_eq!(third.data().unwrap().1[0], proto::DAMAGE2);
    let closed = third.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}

#[test]
fn flag_is_lost_goes_out_on_wire_before_end() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let want = test_want(port, LOCATION);
    hub.sync(Some(want.clone()), Some(dealt(50)));
    let mut peer = Peer::accept(&listener);
    peer.data().unwrap();
    let (_, initial) = peer.data().unwrap();
    assert_eq!(Message::decode(&initial), Some(Message::Damage3(dealt(50))));
    let lost = Totals {
        dealt: 80,
        taken: 20,
        max_dealt: 40,
        flags: proto::FLAG_IS_LOST,
        class_id: 2,
        ..Totals::default()
    };
    hub.sync(Some(want.clone()), Some(lost));
    hub.sync(Some(want), None);
    let (_, final_damage) = peer.data().unwrap();
    assert_eq!(Message::decode(&final_damage), Some(Message::Damage3(lost)));
    let (_, end_message) = peer.data().unwrap();
    assert_eq!(Message::decode(&end_message), Some(Message::End));
    let closed = peer.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}
