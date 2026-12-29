use super::{DELETE_ARMED, DELETE_BUSY, Hit, Info};
use crate::hud::flags::{Flag, Flags};
use std::borrow::Cow;

const BOARD_NAME_MAX: usize = 32;

#[derive(Clone, Copy)]
pub(crate) struct TooltipContext<'name> {
    pub flags: Flags,
    pub board_status: u8,
    pub board_name: Option<&'name str>,
    pub board_delete: u8,
    pub music_track: Option<crate::music::VideoId>,
    pub music_cache_bytes: u64,
}

impl Info {
    pub(in super::super) fn tip(self, is_live: bool) -> &'static str {
        match (self, is_live) {
            (Info::Status, _) => "Stage, run phase and class, plus tokens picked up this stage",
            (Info::Progress, _) => "How far the run has progressed through this stage",
            (Info::RunRow, true) => "Run number and the stage counter of the live run",
            (Info::RunRow, false) => {
                "Run number, start time, stage and deaths; LOST means a boss survived"
            }
            (Info::Boss, true) => {
                "Stage you are clearing or boss you are fighting, numbered by stage"
            }
            (Info::Boss, false) => {
                "Purple STAGE 2 is the clearing on stage 2, red BOSS 2 is its boss"
            }
            (Info::Pages, _) => "Every page of this run in order, S for a stage, B for its boss",
            (Info::Result, _) => {
                "Killed, lost (run ended with it alive) or unfinished, plus fight time"
            }
            (Info::Dealt(0), true) => "Damage per second over the stat window, or across the run",
            (Info::Dealt(0), false) => "All damage you dealt in this fight, across phases",
            (Info::Dealt(1), true) => {
                "Your DPS this fight or stage; between bosses, all run damage"
            }
            (Info::Dealt(1), false) => "Your fight damage divided by the fight time",
            (Info::Dealt(2), true) => {
                "Your damage this fight or stage; between bosses, kills out of fights"
            }
            (Info::Dealt(2), false) => "How long the fight lasted",
            (Info::DealtGraph, _) => {
                "Your damage per second across the fight; lines mark new phases"
            }
            (Info::LastKill, true) => {
                "Live strike vs non-strike split, or your last boss kill credit"
            }
            (Info::LastKill, false) => "Strike vs non-strike damage split for this boss fight",
            (Info::Taken(0), true) => {
                "Damage taken per second over the stat window, or across the run"
            }
            (Info::Taken(0), false) => "All damage you took in this fight or run",
            (Info::Taken(1), true) => {
                "Damage taken per second this fight or stage; between bosses, run total"
            }
            (Info::Taken(1), false) => "Damage taken divided by the fight or run time",
            (Info::Taken(2), true) => {
                "Damage taken this fight or stage; between bosses, biggest hit dealt"
            }
            (Info::Taken(2), false) | (Info::TakenMore(0), true) => "How many times you were hit",
            (Info::TakenGraph, _) => {
                "Damage you took per second across the fight; lines mark new phases"
            }
            (Info::LastHit, _) => "Newest hit on you, who it came from and how long ago",
            (Info::Deaths, _) => "Biggest hit dealt or strike damage share in this fight or run",
            (Info::TakenMore(0), false) | (Info::TakenMore(1), true) => {
                "The largest single hit on you"
            }
            (Info::TakenMore(1), false) | (Info::TakenMore(2), _) => {
                "Damage taken divided by the number of hits"
            }
            (Info::Dealt(_) | Info::Taken(_) | Info::TakenMore(_) | Info::MusicTrack, _) => "",
            (Info::TopAttacks, _) => "The attacks that hurt most and how often each hit",
            (Info::Vr, _) => "SteamVR overlay: green when on, grey without SteamVR, red on errors",
            (Info::LogDot, _) => {
                "VRChat log: green while it's being read, amber while waiting for it"
            }
            (Info::Target, _) => "Who the boss is after, and for how long",
            (Info::Discord, _) => {
                "Discord status: green showing, amber waiting, red refused, grey off"
            }
            (Info::Version, _) => "Running version; a new release shows here when available",
        }
    }
}

impl Hit {
    fn music_tip(self, context: TooltipContext<'_>) -> Option<Cow<'static, str>> {
        match self {
            Hit::Music if context.flags.has(Flag::MusicDeviceFailing) => {
                Some(Cow::Borrowed("Audio device error; the HUD keeps trying"))
            }
            Hit::Music if context.flags.has(Flag::MusicFailing) => Some(Cow::Borrowed(
                "Can't play old music right now; the HUD keeps trying",
            )),
            Hit::Music if context.flags.has(Flag::Music) => Some(Cow::Borrowed(
                "Playing the old Ecliptica music; click to stop",
            )),
            Hit::Music => Some(Cow::Borrowed("Play the old Ecliptica music")),
            Hit::RedoneStageMusic if context.flags.has(Flag::RedoneStageMusic) => Some(
                Cow::Borrowed("Stage-matched music with originals; click for original v0.5 only"),
            ),
            Hit::RedoneStageMusic => Some(Cow::Borrowed(
                "Use stage-matched music tailored to each map instead of v0.5 pools",
            )),
            Hit::MusicVolume => Some(Cow::Borrowed(
                "Old music volume; drag, click or scroll to change it",
            )),
            Hit::MusicCacheClear if context.music_cache_bytes == 0 => {
                Some(Cow::Borrowed("Music cache is already empty"))
            }
            Hit::MusicCacheClear => Some(Cow::Borrowed("Delete cached old music tracks")),
            Hit::MusicMute if context.flags.has(Flag::MusicMuted) => {
                Some(Cow::Borrowed("Unmute old music playback"))
            }
            Hit::MusicMute => Some(Cow::Borrowed("Mute old music without hiding the strip")),
            Hit::MusicSkip if context.flags.has(Flag::MusicReroll) => {
                Some(Cow::Borrowed("Skip to next track"))
            }
            Hit::MusicSkip if context.music_track.is_some() => {
                Some(Cow::Borrowed("Fixed track for this zone"))
            }
            Hit::MusicSkip => Some(Cow::Borrowed("No track to skip")),
            Hit::Info(Info::MusicTrack) if context.flags.has(Flag::MusicDeviceFailing) => Some(
                Cow::Borrowed("Audio output device error; check Windows audio"),
            ),
            Hit::Info(Info::MusicTrack) if context.flags.has(Flag::MusicFailing) => {
                Some(Cow::Borrowed("Can't play this track; the HUD keeps trying"))
            }
            Hit::Info(Info::MusicTrack) if context.flags.has(Flag::MusicMuted) => Some(
                context
                    .music_track
                    .and_then(|id| crate::music::track_info(id.as_str()))
                    .map_or(Cow::Borrowed("Old music is muted"), |info| {
                        Cow::Owned(format!(
                            "{} by {} ({}, muted)",
                            info.title,
                            info.artist,
                            info.origin_summary(),
                        ))
                    }),
            ),
            Hit::Info(Info::MusicTrack) if context.flags.has(Flag::MusicLoading) => Some(
                context
                    .music_track
                    .and_then(|id| crate::music::track_info(id.as_str()))
                    .map_or(Cow::Borrowed("Loading track"), |info| {
                        Cow::Owned(format!(
                            "Loading {} by {} ({})",
                            info.title,
                            info.artist,
                            info.origin_summary(),
                        ))
                    }),
            ),
            Hit::Info(Info::MusicTrack) => Some(
                context
                    .music_track
                    .and_then(|id| crate::music::track_info(id.as_str()))
                    .map_or(Cow::Borrowed("No old music plays in this zone"), |info| {
                        Cow::Owned(format!(
                            "{} by {} ({})",
                            info.title,
                            info.artist,
                            info.origin_summary(),
                        ))
                    }),
            ),
            _ => None,
        }
    }

    fn settings_tip(self) -> Option<Cow<'static, str>> {
        Some(Cow::Borrowed(match self {
            Hit::Settings => "Size, opacity, stat window, sound, old music, Discord and sharing",
            Hit::ScaleDown => "Make the HUD smaller",
            Hit::ScaleUp => "Make the HUD bigger",
            Hit::AlphaDown => "Make the HUD more see-through",
            Hit::AlphaUp => "Make the HUD less see-through",
            Hit::WindowDown => "Average the live DPS and damage taken over fewer seconds",
            Hit::WindowUp => "Average the live DPS and damage taken over more seconds",
            Hit::SoundVolume => "Alert sound volume; drag, click or scroll to change it",
            Hit::VrHand => "Which controller holds the SteamVR overlay; click to switch",
            Hit::VrPlace => "Where the overlay sits on your hand; click to switch",
            Hit::Support => {
                "After you support me on Patreon, you can choose to show your display name and tier on my sites."
            }
            _ => return None,
        }))
    }

    fn board_tip(self, context: TooltipContext<'_>) -> Option<Cow<'static, str>> {
        Some(match self {
            Hit::Board if !context.flags.has(Flag::Board) => {
                Cow::Borrowed("Put your boss kills on ecliptica.whyknot.dev under your VRChat name")
            }
            Hit::Board => match context.board_status {
                crate::board::TAKEN => {
                    Cow::Borrowed("Another PC already put this VRChat name on the leaderboard")
                }
                crate::board::FAILING => {
                    Cow::Borrowed("Can't reach the leaderboard right now; the HUD will try again")
                }
                _ => context.board_name.map_or(
                    Cow::Borrowed("Sending your boss kills to the leaderboard; click to stop"),
                    |name| {
                        let shown: String = name.chars().take(BOARD_NAME_MAX).collect();
                        Cow::Owned(format!("On the leaderboard as {shown}; click to stop"))
                    },
                ),
            },
            Hit::BoardDelete => match context.board_delete {
                DELETE_ARMED => {
                    Cow::Borrowed("Click again to delete your kills from the leaderboard")
                }
                DELETE_BUSY => Cow::Borrowed("Deleting your kills from the leaderboard"),
                _ => Cow::Borrowed("Remove all your kills from ecliptica.whyknot.dev"),
            },
            _ => return None,
        })
    }

    pub(crate) fn tip(self, context: TooltipContext<'_>) -> Cow<'static, str> {
        if let Some(tip) = self
            .music_tip(context)
            .or_else(|| self.settings_tip())
            .or_else(|| self.board_tip(context))
        {
            return tip;
        }
        match self {
            Hit::Pin if context.flags.has(Flag::Topmost) => {
                Cow::Borrowed("Kept above other windows; click to let them cover it")
            }
            Hit::Pin => Cow::Borrowed("Other windows can cover the HUD; click to keep it on top"),
            Hit::Party if context.flags.has(Flag::PartyOpen) => {
                Cow::Borrowed("Close the shared damage window")
            }
            Hit::Party => Cow::Borrowed("Open the shared damage window"),
            Hit::Discord if context.flags.has(Flag::Discord) => {
                Cow::Borrowed("Showing this run as your Discord status; click to stop")
            }
            Hit::Discord => Cow::Borrowed("Show your run as your Discord status, with a join link"),
            Hit::Usage if context.flags.has(Flag::UsageFailing) => Cow::Borrowed(
                "Can't send fight data right now; the HUD tries again every 10 minutes",
            ),
            Hit::Usage if context.flags.has(Flag::Usage) => Cow::Borrowed(
                "Sending boss and damage data with player names removed; click to stop",
            ),
            Hit::Usage => Cow::Borrowed(
                "Send boss and damage data to improve the HUD; player names are removed",
            ),
            Hit::Log if context.flags.has(Flag::LogOpen) => {
                Cow::Borrowed("Close the event log window")
            }
            Hit::Log => Cow::Borrowed("Open the event log window"),
            Hit::Close => Cow::Borrowed("Close the HUD (Esc)"),
            Hit::Update => Cow::Borrowed("Show the update"),
            Hit::UpdateNow => Cow::Borrowed("Download the new version and restart the HUD"),
            Hit::UpdateLater => {
                Cow::Borrowed("Hide this for now; the update label in the corner brings it back")
            }
            Hit::UpdateSkip => Cow::Borrowed("Don't offer this version again"),
            Hit::UsageYes => Cow::Borrowed("Start sending fight data; settings can turn it off"),
            Hit::UsageNo => Cow::Borrowed("Don't send anything; settings can turn it on later"),
            Hit::Mute | Hit::Sound if context.flags.has(Flag::Sound) => {
                Cow::Borrowed("Mute the sound that plays when the boss targets you")
            }
            Hit::Mute | Hit::Sound => {
                Cow::Borrowed("Unmute the sound that plays when the boss targets you")
            }
            Hit::RunPrevious => Cow::Borrowed("Show the previous run"),
            Hit::RunNext => Cow::Borrowed("Show the next run, or the live run after the newest"),
            Hit::FightPrevious => {
                Cow::Borrowed("Show the previous stage or boss fight of this run")
            }
            Hit::FightNext => Cow::Borrowed("Show the next stage or boss fight of this run"),
            Hit::Stages if context.flags.has(Flag::Stages) => {
                Cow::Borrowed("Back to the damage cards for this page")
            }
            Hit::Stages => {
                Cow::Borrowed("Show time, damage and max hit for each stage of this run")
            }
            Hit::Splits => {
                Cow::Borrowed("Each stage counted with its boss fight. The lit row is this page")
            }
            Hit::Info(info) => Cow::Borrowed(info.tip(context.flags.has(Flag::Live))),
            Hit::Settings
            | Hit::ScaleDown
            | Hit::ScaleUp
            | Hit::AlphaDown
            | Hit::AlphaUp
            | Hit::WindowDown
            | Hit::WindowUp
            | Hit::SoundVolume
            | Hit::VrHand
            | Hit::VrPlace
            | Hit::Music
            | Hit::RedoneStageMusic
            | Hit::MusicVolume
            | Hit::MusicCacheClear
            | Hit::MusicMute
            | Hit::MusicSkip
            | Hit::Board
            | Hit::BoardDelete
            | Hit::Support => Cow::Borrowed(""),
        }
    }
}
