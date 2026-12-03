use super::*;

#[test]
#[ignore = "needs the live relay"]
fn live_relay_round_trip() {
    let url = std::env::var("EHUD_E2E_URL").expect("EHUD_E2E_URL");
    let hold: u64 = std::env::var("EHUD_E2E_HOLD_SECS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let second_room = "wrld_00000000-0000-0000-0000-000000000000:54321~region(us)";
    let second_user = "usr_11111111-1111-1111-1111-111111111111";
    let third_user = "usr_22222222-2222-2222-2222-222222222222";
    let first_room_hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let first_room_peer: &'static Hub = Box::leak(Box::new(Hub::new()));
    let second_room_hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let (first_want, second_want, third_want) = (
        live_want(&url, LOCATION, USER_ID),
        live_want(&url, LOCATION, second_user),
        live_want(&url, second_room, third_user),
    );
    for (hub, want) in [
        (first_room_hub, &first_want),
        (first_room_peer, &second_want),
        (second_room_hub, &third_want),
    ] {
        hub.sync(Some(want.clone()), None);
    }
    for hub in [first_room_hub, first_room_peer, second_room_hub] {
        wait_for(|| (hub.poll().link == Link::Connected).then_some(()));
    }
    first_room_hub.sync(Some(first_want.clone()), Some(dealt(1111)));
    first_room_peer.sync(Some(second_want.clone()), Some(dealt(2222)));
    second_room_hub.sync(Some(third_want.clone()), Some(dealt(3333)));
    wait_for(|| is_live_seen(first_room_hub, second_want.member(), 2222).then_some(()));
    wait_for(|| is_live_seen(first_room_peer, first_want.member(), 1111).then_some(()));
    std::thread::sleep(Duration::from_millis(1500));
    for snapshot in first_room_hub
        .poll()
        .snapshots
        .iter()
        .chain(first_room_peer.poll().snapshots.iter())
    {
        assert!(
            !snapshot
                .entries
                .iter()
                .any(|(member, _)| *member == third_want.member())
        );
    }
    assert!(second_room_hub.poll().snapshots.is_empty());
    let fourth_user = "usr_44444444-4444-4444-4444-444444444444";
    let second_room_peer: &'static Hub = Box::leak(Box::new(Hub::new()));
    let fourth_want = live_want(&url, second_room, fourth_user);
    second_room_peer.sync(Some(fourth_want), None);
    wait_for(|| is_live_seen(second_room_peer, third_want.member(), 3333).then_some(()));
    let end = Instant::now() + Duration::from_secs(hold);
    let mut tick = 0u64;
    while Instant::now() < end {
        tick += 1;
        std::thread::sleep(Duration::from_millis(1000));
        for hub in [
            first_room_hub,
            first_room_peer,
            second_room_hub,
            second_room_peer,
        ] {
            assert_eq!(hub.poll().link, Link::Connected, "dropped after {tick} s");
        }
    }
    first_room_hub.sync(Some(first_want.clone()), Some(dealt(5555)));
    wait_for(|| is_live_seen(first_room_peer, first_want.member(), 5555).then_some(()));
    for hub in [
        first_room_hub,
        first_room_peer,
        second_room_hub,
        second_room_peer,
    ] {
        assert!(hub.shutdown(Duration::from_secs(5)));
        assert_eq!(hub.poll().link, Link::Off);
    }
}

#[test]
#[ignore = "needs the live relay"]
fn live_relay_rejoins_after_restart() {
    let url = std::env::var("EHUD_E2E_URL").expect("EHUD_E2E_URL");
    let second_user = "usr_33333333-3333-3333-3333-333333333333";
    let first_hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let second_hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let (first_want, second_want) = (
        live_want(&url, LOCATION, USER_ID),
        live_want(&url, LOCATION, second_user),
    );
    first_hub.sync(Some(first_want.clone()), None);
    second_hub.sync(Some(second_want), None);
    for hub in [first_hub, second_hub] {
        wait_for(|| (hub.poll().link == Link::Connected).then_some(()));
    }
    first_hub.sync(Some(first_want.clone()), Some(dealt(10)));
    wait_for(|| is_live_seen(second_hub, first_want.member(), 10).then_some(()));
    crate::console::say(format_args!("ready for restart"));
    let end = Instant::now() + Duration::from_secs(120);
    while first_hub.poll().link == Link::Connected {
        assert!(Instant::now() < end, "server never restarted");
        std::thread::sleep(Duration::from_millis(100));
    }
    let lost = Instant::now();
    for hub in [first_hub, second_hub] {
        let end = Instant::now() + Duration::from_secs(60);
        while hub.poll().link != Link::Connected {
            assert!(Instant::now() < end, "no reconnect");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    crate::console::say(format_args!(
        "rejoined after {} ms",
        lost.elapsed().as_millis()
    ));
    first_hub.sync(Some(first_want.clone()), Some(dealt(20)));
    let end = Instant::now() + Duration::from_secs(10);
    while !is_live_seen(second_hub, first_want.member(), 20) {
        assert!(Instant::now() < end, "no snap after rejoin");
        std::thread::sleep(Duration::from_millis(50));
    }
    for hub in [first_hub, second_hub] {
        assert!(hub.shutdown(Duration::from_secs(5)));
    }
}

#[test]
#[ignore = "needs the live relay"]
fn live_relay_catches_up_a_late_joiner() {
    let url = std::env::var("EHUD_E2E_URL").expect("EHUD_E2E_URL");
    let second_user = "usr_55555555-5555-5555-5555-555555555555";
    let (sharer, late) = (hub(), hub());
    let (first_want, second_want) = (
        live_want(&url, LOCATION, USER_ID),
        live_want(&url, LOCATION, second_user),
    );
    sharer.sync(Some(first_want), None);
    wait_for(|| (sharer.poll().link == Link::Connected).then_some(()));
    let sample = super::super::proto::tests::sample();
    sharer.share_run(Some(sample.clone()), 1500);
    std::thread::sleep(Duration::from_millis(RUN_GAP_MS + 2500));
    late.sync(Some(second_want.clone()), None);
    let runs = wait_for(|| Some(late.poll().runs).filter(|list| !list.is_empty()));
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].room, second_want.room());
    assert!((2..=4).contains(&runs[0].held), "{}", runs[0].held);
    let got = runs[0].summary(1500 + u64::from(runs[0].held)).unwrap();
    assert_eq!(got.stages, sample.stages);
    assert_eq!(got.marks.len(), sample.marks.len());
    for (got_mark, sample_mark) in got.marks.iter().zip(&sample.marks) {
        assert_eq!(
            (got_mark.name.as_str(), got_mark.is_boss),
            (sample_mark.name.as_str(), sample_mark.is_boss)
        );
        assert!(
            sample_mark.start.abs_diff(got_mark.start) <= 10,
            "{} {}",
            got_mark.start,
            sample_mark.start
        );
    }
    let more = Summary {
        stages: Some(4),
        ..sample
    };
    sharer.share_run(Some(more), 1600);
    let runs = wait_for(|| Some(late.poll().runs).filter(|list| !list.is_empty()));
    assert_eq!(runs[0].summary(1600).unwrap().stages, Some(4));
    sharer.share_run(None, 1700);
    std::thread::sleep(Duration::from_millis(2500));
    assert!(late.poll().runs.is_empty());
    assert!(sharer.poll().runs.is_empty());
    for client in [sharer, late] {
        assert!(client.shutdown(Duration::from_secs(5)));
    }
}

#[test]
fn client_shares_its_run_and_reads_peer_runs() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let want = test_want(port, LOCATION);
    hub.sync(Some(want.clone()), None);
    let mut peer = Peer::accept(&listener);
    assert_eq!(peer.data().unwrap().1[0], 0x01);
    wait_for(|| (hub.poll().link == Link::Connected).then_some(()));
    assert_eq!(peer.run(), [RUN]);
    let sample = super::super::proto::tests::sample();
    hub.share_run(Some(sample.clone()), 1500);
    let sent = peer.run();
    let got = decode_run(&sent[1..], 1500).unwrap();
    let shift = sample.start - got.start;
    assert!(shift <= 10, "{shift}");
    assert_eq!(got.stages, Some(3));
    for (got_mark, sample_mark) in got.marks.iter().zip(&sample.marks) {
        assert_eq!(
            (got_mark.name.as_str(), got_mark.start + shift),
            (sample_mark.name.as_str(), sample_mark.start)
        );
    }
    let mut frame = vec![RUNS];
    frame.extend_from_slice(&42u32.to_le_bytes());
    frame.extend_from_slice(&sent[1..]);
    peer.send(0x2, &frame);
    let runs = wait_for(|| Some(hub.poll().runs).filter(|list| !list.is_empty()));
    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].held, runs[0].room), (42, want.room()));
    assert_eq!(runs[0].summary(1542 + shift), Some(sample));
    peer.send(0x2, &[RUNS, 1, 2]);
    peer.send(0x2, &[0x03]);
    let snapshots = wait_for(|| Some(hub.poll().snapshots).filter(|list| !list.is_empty()));
    assert_eq!(snapshots[0].entries.len(), 0);
    assert_eq!(hub.poll().link, Link::Connected);
    hub.share_run(None, 1600);
    assert_eq!(peer.run(), [RUN]);
    let closed = peer.close_later();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert_eq!(closed.join().unwrap(), 1001);
}
