use super::*;

#[test]
fn hit_test_regions() {
    let renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let closed =
        |point_x, point_y| renderer.hit_test_where(point_x, point_y, |hit| !is_settings_hit(hit));
    let (mute_x, mute_y, mute_width, mute_height) = Hit::Mute.bounds();
    assert!(mute_x >= 14 && mute_x + mute_width <= LOGICAL_WIDTH - 14);
    assert!(mute_y >= 82 && mute_y + mute_height <= 178);
    assert_eq!(closed(mute_x, mute_y), Some(Hit::Mute));
    assert_eq!(
        closed(mute_x + mute_width - 1, mute_y + mute_height - 1),
        Some(Hit::Mute)
    );
    assert_ne!(closed(mute_x - 1, mute_y), Some(Hit::Mute));
    assert_ne!(closed(mute_x, mute_y + mute_height), Some(Hit::Mute));
    assert_eq!(closed(mute_x + mute_width, mute_y), None);
    assert_eq!(closed(200, 140), Some(Hit::Info(Info::Result)));
    assert_eq!(renderer.hit_test(LOGICAL_WIDTH - 1, 0), Some(Hit::Close));
    assert_eq!(renderer.hit_test(324, 35), Some(Hit::Close));
    assert_eq!(renderer.hit_test(323, 35), Some(Hit::Log));
    assert_eq!(renderer.hit_test(292, 0), Some(Hit::Log));
    assert_eq!(renderer.hit_test(291, 0), Some(Hit::Pin));
    assert_eq!(renderer.hit_test(260, 35), Some(Hit::Pin));
    assert_eq!(renderer.hit_test(259, 0), Some(Hit::Settings));
    assert_eq!(renderer.hit_test(228, 35), Some(Hit::Settings));
    assert_eq!(renderer.hit_test(227, 0), Some(Hit::Party));
    assert_eq!(renderer.hit_test(196, 35), Some(Hit::Party));
    assert_eq!(renderer.hit_test(195, 0), None);
    assert_eq!(SETTINGS_HIT.0 + SETTINGS_HIT.2, PIN_HIT.0);
    assert_eq!(PARTY_HIT.0 + PARTY_HIT.2, SETTINGS_HIT.0);
    let (pin_x, pin_y, pin_width, pin_height) = PIN_BUTTON;
    let (pin_hit_x, pin_hit_y, pin_hit_width, pin_hit_height) = PIN_HIT;
    assert!(
        pin_x >= pin_hit_x
            && pin_y >= pin_hit_y
            && pin_x + pin_width <= pin_hit_x + pin_hit_width
            && pin_y + pin_height <= pin_hit_y + pin_hit_height
    );
    assert_eq!(pin_hit_x + pin_hit_width, LOG_HIT.0);
    assert_eq!(renderer.hit_test(323, 36), Some(Hit::Info(Info::Status)));
    assert_eq!(
        renderer.hit_test(230, LOGICAL_HEIGHT - 32),
        Some(Hit::Update)
    );
    assert_eq!(renderer.hit_test(229, LOGICAL_HEIGHT - 1), None);
    let (discord_x, discord_y, discord_width, discord_height) = DISCORD_DOT;
    let dot = Some(Hit::Info(Info::Discord));
    assert_eq!(renderer.hit_test(discord_x, discord_y), dot);
    assert_eq!(
        renderer.hit_test(
            discord_x + discord_width - 1,
            discord_y + discord_height - 1
        ),
        dot
    );
    assert_ne!(renderer.hit_test(discord_x + discord_width, discord_y), dot);
    assert!(discord_x + discord_width <= UPDATE_HIT.0);
    for (bounds, hit) in [
        (Hit::RunPrevious.bounds(), Hit::RunPrevious),
        (Hit::RunNext.bounds(), Hit::RunNext),
        (Hit::FightPrevious.bounds(), Hit::FightPrevious),
        (Hit::FightNext.bounds(), Hit::FightNext),
    ] {
        let (point_x, point_y, width, height) = bounds;
        assert_eq!(
            renderer.hit_test_where(point_x, point_y, |found| found == hit),
            Some(hit)
        );
        assert_eq!(
            renderer.hit_test_where(point_x + width - 1, point_y + height - 1, |found| found
                == hit),
            Some(hit)
        );
        assert_ne!(
            renderer.hit_test(point_x + width, point_y + height),
            Some(hit)
        );
    }
}

#[test]
fn settings_hits_sit_inside_the_settings_card() {
    let renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    for (bounds, hit) in [
        (Hit::ScaleDown.bounds(), Hit::ScaleDown),
        (Hit::ScaleUp.bounds(), Hit::ScaleUp),
        (Hit::AlphaDown.bounds(), Hit::AlphaDown),
        (Hit::AlphaUp.bounds(), Hit::AlphaUp),
        (Hit::WindowDown.bounds(), Hit::WindowDown),
        (Hit::WindowUp.bounds(), Hit::WindowUp),
        (Hit::Sound.bounds(), Hit::Sound),
        (Hit::SoundVolume.bounds(), Hit::SoundVolume),
        (Hit::Music.bounds(), Hit::Music),
        (Hit::MusicVolume.bounds(), Hit::MusicVolume),
        (Hit::Discord.bounds(), Hit::Discord),
        (Hit::Usage.bounds(), Hit::Usage),
        (Hit::Board.bounds(), Hit::Board),
        (Hit::BoardDelete.bounds(), Hit::BoardDelete),
    ] {
        let (point_x, point_y, width, height) = bounds;
        assert!(is_settings_hit(hit));
        assert_eq!(renderer.hit_test(point_x, point_y), Some(hit));
        assert_eq!(
            renderer.hit_test(point_x + width - 1, point_y + height - 1),
            Some(hit)
        );
        let (card_x, card_y, card_width, card_height) = SETTINGS_CARD;
        let card_y = card_y + BODY_OFFSET_Y;
        assert!(
            point_x >= card_x + 12 && point_x + width <= card_x + card_width - 12,
            "{hit:?}"
        );
        assert!(
            point_y >= card_y + 12 && point_y + height <= card_y + card_height - 12,
            "{hit:?}"
        );
    }
}

#[test]
fn log_hit_test_regions() {
    let renderer = Renderer::new(96, LOG_WIDTH, LOG_HEIGHT);
    assert_eq!(
        renderer.log_hit_test(LOG_WIDTH - 1, 0, None),
        Some(LogHit::Close)
    );
    assert_eq!(renderer.log_hit_test(379, 10, None), None);
    for (filter, _, tab_x, tab_width) in LOG_TABS {
        assert_eq!(
            renderer.log_hit_test(tab_x, LOG_TAB_TOP, None),
            Some(LogHit::Tab(filter))
        );
        assert_eq!(
            renderer.log_hit_test(
                tab_x + tab_width - 1,
                LOG_TAB_TOP + LOG_TAB_HEIGHT - 1,
                None
            ),
            Some(LogHit::Tab(filter))
        );
    }
    assert_eq!(
        renderer.log_hit_test(20, LOG_TAB_TOP + 2, None),
        Some(LogHit::Title)
    );
    assert_eq!(
        renderer.log_hit_test(100, LOG_TAB_TOP + 2, None),
        Some(LogHit::Count)
    );
    assert!(!LogHit::Count.is_clickable());
    assert!(LogHit::Close.is_clickable());
    let (track_x, track_y, _, track_height) = LOG_TRACK;
    assert_eq!(renderer.log_hit_test(track_x, track_y, None), None);
    assert_eq!(
        renderer.log_hit_test(track_x, track_y + 10, Some((0, 40))),
        Some(LogHit::Thumb)
    );
    assert_eq!(
        renderer.log_hit_test(track_x, track_y + 40, Some((0, 40))),
        Some(LogHit::Track)
    );
    assert_eq!(
        renderer.log_hit_test(track_x, track_y + track_height, Some((0, 40))),
        None
    );
    let (body_x, body_y, body_width, body_height) = LOG_BODY;
    assert!(body_x + body_width <= track_x);
    assert_eq!(body_y + body_height, LOG_HEIGHT - 10);
}

#[test]
fn music_strip_and_shifted_footer_hits() {
    let off_renderer = Renderer::for_main(96, false);
    assert_eq!(
        off_renderer.hit_test(MUSIC_SKIP_HIT.0 + 4, MUSIC_SKIP_HIT.1 + 4),
        Some(Hit::Update)
    );
    assert_eq!(
        off_renderer.hit_test(100, MUSIC_STRIP_TOP + 10),
        Some(Hit::Info(Info::LogDot))
    );

    let on_renderer = Renderer::for_main(96, true);
    assert_eq!(
        on_renderer.hit_test(MUSIC_SKIP_HIT.0 + 4, MUSIC_SKIP_HIT.1 + 4),
        Some(Hit::MusicSkip)
    );
    assert_eq!(
        on_renderer.hit_test(100, MUSIC_STRIP_TOP + 10),
        Some(Hit::Info(Info::MusicTrack))
    );
    let shifted_footer = footer_top(true);
    assert_eq!(
        on_renderer.hit_test(30, shifted_footer + 10),
        Some(Hit::Info(Info::Vr))
    );
    assert_eq!(
        on_renderer.hit_test(100, shifted_footer + 10),
        Some(Hit::Info(Info::LogDot))
    );
    assert_eq!(
        on_renderer.hit_test(160, shifted_footer + 10),
        Some(Hit::Info(Info::Discord))
    );
    assert_eq!(
        on_renderer.hit_test(315, shifted_footer + 10),
        Some(Hit::Update)
    );
}
