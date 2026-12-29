//! Following the speaker onto a track that was lined up.
//!
//! Once a track is in the speaker's own queue, the speaker moves on to it by
//! itself, and nothing can take it out again. So at the end of a track the
//! player does not start the next one: it looks at what the speaker does and
//! lets [`follow`] decide. The rule is that the party follows the speaker
//! for as long as the speaker makes a sound, because whatever it plays, the
//! lined-up track comes after it. Only a speaker that fell silent is started
//! by hand.

use p2panda_core::Hash;

use crate::op::TrackId;

/// The player lines the next track up once the track that plays has this
/// much left or less, in microseconds.
pub const LINE_UP_LEAD: u64 = 20_000_000;

/// With less than this left, in microseconds, a track is not lined up any
/// more: the hand-over might reach the speaker after the track ended, and
/// would then sit in its queue behind nothing.
pub const LINE_UP_MARGIN: u64 = 3_000_000;

/// How long a speaker gets to show that it moved on, in microseconds. What
/// Spotify reports trails the speaker.
pub const SPEAKER_LAG: u64 = 3_000_000;

/// How often the player looks at the speaker while it follows it, in
/// microseconds: at first, and once that brought nothing for a while.
pub const LOOK_EVERY: u64 = 1_000_000;
pub const LOOK_EVERY_LATER: u64 = 5_000_000;

/// How long the player looks often, in microseconds.
const LOOK_OFTEN_FOR: u64 = 10_000_000;

/// A paused track counts as paused by a listener when it is at least this
/// far from its start and from its end, in milliseconds. A track that ran
/// out with nothing after it rests at one of the two.
const PAUSE_EDGE_MS: u32 = 2_000;

/// What the speaker says it is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    /// The track it is on. `None` for something that is not a track.
    pub track: Option<TrackId>,
    pub progress_ms: u32,
    /// `false` when it is paused or ran out.
    pub playing: bool,
}

/// What the player needs to follow its speaker onto a lined-up track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Follow {
    pub term: u64,
    /// Id of the `TrackLinedUp` operation.
    pub line_up: Hash,
    /// The track that is over, and its length.
    pub previous: TrackId,
    pub previous_ms: u32,
    /// The track in the speaker's queue, and its length.
    pub handed: TrackId,
    pub duration_ms: u32,
    /// What the party wants to hear next. That is `handed`, unless it was
    /// taken out of the party since: then it is the head of the queue, or
    /// nothing.
    pub wanted: Option<TrackId>,
    /// When `previous` was over on the player's clock, in microseconds.
    pub since: u64,
    /// The host cut `previous` short: the speaker has to move on now.
    pub skipped: bool,
}

/// What this run of the player loop knows about a line-up beyond what the
/// party says. Lost when the app restarts, and then the line-up is believed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tried {
    /// The speaker refused the track, or could not be reached.
    pub failed: bool,
    /// When the speaker was told to skip to the next track in its queue, in
    /// microseconds.
    pub skipped_at: Option<u64>,
}

/// What to do about a lined-up track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Followed {
    /// The speaker is on the lined-up track: record it as started, this far
    /// in, and do not start it again.
    Started { progress_ms: u32 },
    /// The speaker will not get there by itself, or is on a track the party
    /// took out: start [`Follow::wanted`], or stop the music if there is
    /// none.
    Start,
    /// Tell the speaker to skip to the next track in its queue, then look
    /// again.
    Skip,
    /// Look again at this time, in microseconds.
    Look { at: u64 },
}

/// Whether a track can be handed to the speaker now: only while it plays the
/// track the party says is playing. A speaker that is silent or on something
/// else would keep the track in its queue for later.
#[must_use]
pub fn may_line_up(heard: Option<&Heard>, playing: &TrackId) -> bool {
    heard.is_some_and(|heard| heard.playing && heard.track.as_ref() == Some(playing))
}

/// What the player does next about a lined-up track, from what its speaker
/// says. `None` for `heard` is a speaker with nothing on.
#[must_use]
pub fn follow(follow: &Follow, heard: Option<&Heard>, tried: Tried, now: u64) -> Followed {
    let stands = follow.wanted.as_ref() == Some(&follow.handed);
    let there = heard.filter(|heard| {
        heard.track.as_ref() == Some(&follow.handed) && (heard.playing || heard.progress_ms > 0)
    });
    if let Some(heard) = there {
        return if stands {
            Followed::Started {
                progress_ms: heard.progress_ms,
            }
        } else {
            // It is out of the speaker's queue now, so it can be replaced.
            Followed::Start
        };
    }
    if tried.failed {
        return Followed::Start;
    }
    let soon = now.saturating_add(LOOK_EVERY);
    // The speaker was told to skip: give it a moment to show that it did.
    if let Some(told) = tried.skipped_at {
        let settled = told.saturating_add(SPEAKER_LAG);
        return if now < settled {
            Followed::Look {
                at: soon.min(settled),
            }
        } else {
            Followed::Start
        };
    }
    if heard.is_some_and(|heard| heard.playing) {
        return if follow.skipped {
            Followed::Skip
        } else {
            Followed::Look {
                at: later(follow, now),
            }
        };
    }
    if follow.skipped {
        return Followed::Start;
    }
    if heard.is_some_and(|heard| paused_by_a_listener(follow, heard)) {
        return Followed::Look {
            at: later(follow, now),
        };
    }
    let settled = follow.since.saturating_add(SPEAKER_LAG);
    if now < settled {
        return Followed::Look {
            at: soon.min(settled),
        };
    }
    // Silent, and long enough for the whole track: this device slept
    // through it. It played without anyone writing it down.
    let length = u64::from(follow.duration_ms) * 1_000;
    if stands && length > 0 && now >= settled.saturating_add(length) {
        let ago = now.saturating_sub(follow.since) / 1_000;
        return Followed::Started {
            progress_ms: u32::try_from(ago).unwrap_or(u32::MAX),
        };
    }
    Followed::Start
}

/// When to look again while the speaker is busy with something else.
fn later(follow: &Follow, now: u64) -> u64 {
    let often = now < follow.since.saturating_add(LOOK_OFTEN_FOR);
    now.saturating_add(if often { LOOK_EVERY } else { LOOK_EVERY_LATER })
}

/// Whether the speaker rests in the middle of the track that was playing.
fn paused_by_a_listener(follow: &Follow, heard: &Heard) -> bool {
    heard.track.as_ref() == Some(&follow.previous)
        && heard.progress_ms > PAUSE_EDGE_MS
        && heard.progress_ms.saturating_add(PAUSE_EDGE_MS) < follow.previous_ms
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::track;

    const SECOND: u64 = 1_000_000;
    /// When "song" was over.
    const OVER: u64 = 500 * SECOND;

    /// "next" is in the speaker's queue behind "song", three minutes each.
    fn handed() -> Follow {
        Follow {
            term: 1,
            line_up: Hash::digest("line-up"),
            previous: track("song"),
            previous_ms: 180_000,
            handed: track("next"),
            duration_ms: 180_000,
            wanted: Some(track("next")),
            since: OVER,
            skipped: false,
        }
    }

    fn on(id: &str, progress_ms: u32, playing: bool) -> Heard {
        Heard {
            track: Some(track(id)),
            progress_ms,
            playing,
        }
    }

    fn decide(follow: &Follow, heard: Option<&Heard>, now: u64) -> Followed {
        super::follow(follow, heard, Tried::default(), now)
    }

    #[test]
    fn a_track_is_handed_over_only_while_the_speaker_plays_what_the_party_plays() {
        let song = track("song");

        assert!(may_line_up(Some(&on("song", 170_000, true)), &song));
        assert!(
            !may_line_up(Some(&on("song", 170_000, false)), &song),
            "paused: the track would wait in its queue"
        );
        assert!(!may_line_up(Some(&on("other", 5_000, true)), &song));
        assert!(!may_line_up(None, &song));
    }

    #[test]
    fn a_speaker_that_moved_on_by_itself_is_recorded_and_not_started_again() {
        let decided = decide(&handed(), Some(&on("next", 1_200, true)), OVER + SECOND);

        assert_eq!(decided, Followed::Started { progress_ms: 1_200 });
    }

    #[test]
    fn a_speaker_still_on_the_last_track_is_waited_for() {
        let late = on("song", 150_000, true);

        assert_eq!(
            decide(&handed(), Some(&late), OVER + SECOND),
            Followed::Look {
                at: OVER + 2 * SECOND
            },
            "a listener paused it for a while, or went back in it"
        );
        assert_eq!(
            decide(&handed(), Some(&late), OVER + 30 * SECOND),
            Followed::Look {
                at: OVER + 35 * SECOND
            },
            "still waiting, and asking less often"
        );
    }

    #[test]
    fn a_speaker_that_plays_something_else_is_waited_for() {
        let decided = decide(
            &handed(),
            Some(&on("other", 9_000, true)),
            OVER + 4 * SECOND,
        );

        assert_eq!(
            decided,
            Followed::Look {
                at: OVER + 5 * SECOND
            },
            "the lined-up track comes after it"
        );
    }

    #[test]
    fn a_pause_by_a_listener_is_followed() {
        let decided = decide(
            &handed(),
            Some(&on("song", 90_000, false)),
            OVER + 60 * SECOND,
        );

        assert_eq!(
            decided,
            Followed::Look {
                at: OVER + 65 * SECOND
            }
        );
    }

    #[test]
    fn a_speaker_that_fell_silent_is_started_after_a_moment() {
        for silent in [
            None,
            Some(on("song", 0, false)),
            Some(on("song", 179_500, false)),
        ] {
            assert_eq!(
                decide(&handed(), silent.as_ref(), OVER + SECOND),
                Followed::Look {
                    at: OVER + 2 * SECOND
                },
                "what the speaker reports can trail it: {silent:?}"
            );
            assert_eq!(
                decide(&handed(), silent.as_ref(), OVER + SPEAKER_LAG),
                Followed::Start,
                "{silent:?}"
            );
        }
    }

    #[test]
    fn a_hand_over_that_failed_is_started_as_before() {
        let tried = Tried {
            failed: true,
            skipped_at: None,
        };

        let decided = follow(&handed(), Some(&on("song", 179_000, true)), tried, OVER);

        assert_eq!(decided, Followed::Start);
    }

    #[test]
    fn a_device_that_slept_through_the_track_records_it_as_played() {
        let slept = 180 * SECOND + SPEAKER_LAG;

        assert_eq!(
            decide(&handed(), None, OVER + slept - 1),
            Followed::Start,
            "not long enough to have played all of it"
        );
        assert_eq!(
            decide(&handed(), None, OVER + slept),
            Followed::Started {
                progress_ms: 183_000
            },
            "it started when the last one ended"
        );
    }

    #[test]
    fn a_device_that_slept_through_part_of_the_track_records_where_it_is() {
        let decided = decide(
            &handed(),
            Some(&on("next", 95_000, true)),
            OVER + 95 * SECOND,
        );

        assert_eq!(
            decided,
            Followed::Started {
                progress_ms: 95_000
            }
        );
    }

    #[test]
    fn a_skip_tells_the_speaker_to_move_on_once() {
        let skipped = Follow {
            skipped: true,
            ..handed()
        };
        let now = 400 * SECOND;
        let still = on("song", 60_000, true);

        assert_eq!(decide(&skipped, Some(&still), now), Followed::Skip);

        let told = Tried {
            failed: false,
            skipped_at: Some(now),
        };
        assert_eq!(
            follow(&skipped, Some(&still), told, now + SECOND),
            Followed::Look {
                at: now + 2 * SECOND
            },
            "not told twice: that would skip the lined-up track too"
        );
        assert_eq!(
            follow(
                &skipped,
                Some(&on("next", 400, true)),
                told,
                now + 2 * SECOND
            ),
            Followed::Started { progress_ms: 400 }
        );
        assert_eq!(
            follow(&skipped, Some(&still), told, now + SPEAKER_LAG),
            Followed::Start,
            "the speaker did not move: start it"
        );
    }

    #[test]
    fn a_skip_on_a_silent_speaker_starts_the_track() {
        let skipped = Follow {
            skipped: true,
            ..handed()
        };

        assert_eq!(decide(&skipped, None, 400 * SECOND), Followed::Start);
        assert_eq!(
            decide(&skipped, Some(&on("next", 0, true)), 400 * SECOND),
            Followed::Started { progress_ms: 0 },
            "the speaker was already there"
        );
    }

    #[test]
    fn a_track_that_was_taken_out_is_replaced_once_the_speaker_is_on_it() {
        let taken_out = Follow {
            wanted: Some(track("third")),
            ..handed()
        };

        assert_eq!(
            decide(&taken_out, Some(&on("song", 179_000, true)), OVER),
            Followed::Look { at: OVER + SECOND },
            "replacing it now would leave it in the speaker's queue"
        );
        assert_eq!(
            decide(&taken_out, Some(&on("next", 300, true)), OVER + SECOND),
            Followed::Start
        );
        assert_eq!(
            decide(&taken_out, None, OVER + 200 * SECOND),
            Followed::Start,
            "nobody says it played"
        );
    }
}
