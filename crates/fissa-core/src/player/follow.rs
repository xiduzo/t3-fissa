//! Following the speaker onto the tracks that were lined up.
//!
//! Once a track is in the speaker's own queue, the speaker moves on to it by
//! itself, and nothing can take it out again. So at the end of a track the
//! player does not start the next one: it looks at what the speaker does and
//! lets [`follow`] decide. The rule is that the party follows the speaker
//! for as long as the speaker makes a sound, because whatever it plays, the
//! lined-up tracks come after it. Only a speaker that fell silent is started
//! by hand.
//!
//! The device may have slept while its speaker went through several tracks.
//! Then the player writes down what it missed, one track at a time and each
//! with the time it started, before the one that plays now. A track the party
//! took out meanwhile is not written down, also when the speaker played it:
//! the party does not count it, as when the player is awake to pass it over.

use std::collections::BTreeMap;

use p2panda_core::Hash;

use crate::op::TrackId;
use crate::party::LinedUp;

/// How many tracks the speaker of a player that is away holds: a device the
/// system may stop soon hands this many over at once.
pub const HAND_AHEAD: usize = 3;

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

/// What the player needs to follow its speaker onto the lined-up tracks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Follow {
    pub term: u64,
    /// The track that is over, and its length.
    pub previous: TrackId,
    pub previous_ms: u32,
    /// The tracks the speaker holds, first to last. At least one.
    pub held: Vec<LinedUp>,
    /// What the party wants to hear next. That is the first of `held` that
    /// still stands. With none it is the head of the queue, or nothing.
    pub wanted: Option<TrackId>,
    /// When `previous` was over on the player's clock, in microseconds.
    pub since: u64,
    /// The host cut `previous` short: the speaker has to move on now.
    pub skipped: bool,
}

impl Follow {
    /// How long the speaker takes over what it holds ahead of this place, in
    /// microseconds. It plays a track that was taken out too when nobody is
    /// awake to pass it over.
    fn ahead_of(&self, place: usize) -> u64 {
        let ahead = self.held.iter().take(place).map(LinedUp::length);
        ahead.fold(0, u64::saturating_add)
    }

    /// The track at this place played and is over. It started when all before
    /// it were through, or earlier if the speaker was past it by `over_by`.
    fn went_by(&self, place: usize, over_by: u64, now: u64) -> Followed {
        let next = &self.held[place];
        let started_at = self
            .since
            .saturating_add(self.ahead_of(place))
            .min(over_by.saturating_sub(next.length()));
        Followed::Started {
            track: next.track.clone(),
            duration_ms: next.duration_ms,
            progress_ms: u32::try_from(now.saturating_sub(started_at) / 1_000).unwrap_or(u32::MAX),
        }
    }
}

/// What this run of the player loop knows about a line-up beyond what the
/// party says. Lost when the app restarts, and then the line-up is believed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tried {
    /// The speaker refused the track, or could not be reached.
    pub failed: bool,
    /// When the speaker was told to skip to this track, in microseconds.
    pub skipped_at: Option<u64>,
}

/// What was tried, by the id of the `TrackLinedUp`.
pub type Tries = BTreeMap<Hash, Tried>;

/// What to do about the lined-up tracks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Followed {
    /// The speaker is on this lined-up track, or was: record it as started,
    /// this long ago, and do not start it again. Then ask again: more may
    /// have played.
    Started {
        track: TrackId,
        duration_ms: u32,
        progress_ms: u32,
    },
    /// The speaker will not get there by itself, or is on a track the party
    /// took out with nothing after it: start [`Follow::wanted`], or stop the
    /// music if there is none.
    Start,
    /// Tell the speaker to skip to the next track in its queue, which is this
    /// line-up, then look again.
    Skip { to: Hash },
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

/// What the player does next about the lined-up tracks, from what its
/// speaker says. `None` for `heard` is a speaker with nothing on.
#[must_use]
pub fn follow(follow: &Follow, heard: Option<&Heard>, known: &Tries, now: u64) -> Followed {
    let first = follow.held.iter().position(|next| next.stands);
    let there = heard.and_then(|heard| Some((heard, place_of(follow, heard)?)));
    if let Some((heard, place)) = there {
        let began = now.saturating_sub(u64::from(heard.progress_ms) * 1_000);
        return match first {
            // The speaker went through it while this device slept.
            Some(first) if first < place => {
                let between = follow.ahead_of(place) - follow.ahead_of(first + 1);
                follow.went_by(first, began.saturating_sub(between), now)
            }
            Some(first) if first == place => Followed::Started {
                track: follow.held[place].track.clone(),
                duration_ms: follow.held[place].duration_ms,
                progress_ms: heard.progress_ms,
            },
            // It is out of the speaker's queue now, so it can be passed over.
            _ => follow.held.get(place + 1).map_or(Followed::Start, |next| {
                let tried = known.get(&next.id).copied().unwrap_or_default();
                skip_to(next, tried, now)
            }),
        };
    }
    let Some(next) = follow.held.first() else {
        return Followed::Start;
    };
    let tried = known.get(&next.id).copied().unwrap_or_default();
    if tried.failed {
        return Followed::Start;
    }
    if let Some(first) = first.filter(|first| missed(follow, *first, heard, now)) {
        return follow.went_by(first, now, now);
    }
    let playing = heard.is_some_and(|heard| heard.playing);
    if follow.skipped && (playing || tried.skipped_at.is_some()) {
        return skip_to(next, tried, now);
    }
    if playing {
        return Followed::Look {
            at: later(follow, now),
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
            at: now.saturating_add(LOOK_EVERY).min(settled),
        };
    }
    Followed::Start
}

/// Which of the tracks it holds the speaker is on, if it is on one.
fn place_of(follow: &Follow, heard: &Heard) -> Option<usize> {
    if !heard.playing && heard.progress_ms == 0 {
        return None;
    }
    let mut held = follow.held.iter();
    held.position(|next| heard.track.as_ref() == Some(&next.track))
}

/// Tells the speaker to skip to the next track it holds, once. After that it
/// gets a moment to show that it did.
fn skip_to(next: &LinedUp, tried: Tried, now: u64) -> Followed {
    if tried.failed {
        return Followed::Start;
    }
    let Some(told) = tried.skipped_at else {
        return Followed::Skip { to: next.id };
    };
    let settled = told.saturating_add(SPEAKER_LAG);
    if now < settled {
        Followed::Look {
            at: now.saturating_add(LOOK_EVERY).min(settled),
        }
    } else {
        Followed::Start
    }
}

/// Whether the track at this place played while this device slept, though
/// the speaker is on none of its tracks now. It fell silent, or something
/// else began to play, only after the track had the time to be through.
fn missed(follow: &Follow, place: usize, heard: Option<&Heard>, now: u64) -> bool {
    let through = follow.since.saturating_add(follow.ahead_of(place + 1));
    let lag = SPEAKER_LAG;
    follow.held[place].duration_ms > 0
        && match heard {
            Some(heard) if heard.track.as_ref() == Some(&follow.previous) => {
                !heard.playing
                    && !paused_by_a_listener(follow, heard)
                    && now >= through.saturating_add(lag)
            }
            Some(heard) if heard.playing => {
                let began = now.saturating_sub(u64::from(heard.progress_ms) * 1_000);
                began.saturating_add(lag) >= through && now >= through
            }
            _ => now >= through.saturating_add(lag),
        }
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
    /// How long every track is.
    const LONG: u64 = 180 * SECOND;

    fn id(of: &str) -> Hash {
        Hash::digest(of)
    }

    /// The speaker holds these behind "song", three minutes each. One with a
    /// `-` in front was taken out of the party.
    fn holding(tracks: &[&str]) -> Follow {
        let held: Vec<LinedUp> = tracks
            .iter()
            .map(|name| {
                let track_id = name.trim_start_matches('-');
                LinedUp {
                    id: id(track_id),
                    track: track(track_id),
                    term: 1,
                    duration_ms: 180_000,
                    at: 0,
                    stands: !name.starts_with('-'),
                }
            })
            .collect();
        let first = held.iter().find(|next| next.stands);
        Follow {
            term: 1,
            previous: track("song"),
            previous_ms: 180_000,
            wanted: first.map(|next| next.track.clone()),
            held,
            since: OVER,
            skipped: false,
        }
    }

    /// "next" is in the speaker's queue behind "song".
    fn handed() -> Follow {
        holding(&["next"])
    }

    fn on(id: &str, progress_ms: u32, playing: bool) -> Heard {
        Heard {
            track: Some(track(id)),
            progress_ms,
            playing,
        }
    }

    fn started(id: &str, progress_ms: u32) -> Followed {
        Followed::Started {
            track: track(id),
            duration_ms: 180_000,
            progress_ms,
        }
    }

    fn decide(follow: &Follow, heard: Option<&Heard>, now: u64) -> Followed {
        super::follow(follow, heard, &Tries::new(), now)
    }

    /// Follows until there is nothing more to write down. Gives each track
    /// with when it started, and what the player does then.
    fn catch_up(
        mut from: Follow,
        heard: Option<&Heard>,
        now: u64,
    ) -> (Vec<(String, u64)>, Option<Followed>) {
        let mut wrote = Vec::new();
        while !from.held.is_empty() {
            let Followed::Started {
                track,
                duration_ms,
                progress_ms,
            } = decide(&from, heard, now)
            else {
                return (wrote, Some(decide(&from, heard, now)));
            };
            let started_at = now - u64::from(progress_ms) * 1_000;
            wrote.push((track.0.clone(), started_at));
            let ends = started_at + u64::from(duration_ms) * 1_000;
            // What the fold leaves after the play.
            let at = from.held.iter().position(|next| next.track == track);
            from.held.drain(..=at.expect("the speaker held it"));
            from.previous = track;
            from.since = ends;
            from.skipped = false;
            if now < ends {
                break;
            }
        }
        (wrote, None)
    }

    fn wrote(all: &[(&str, u64)]) -> Vec<(String, u64)> {
        all.iter().map(|(id, at)| ((*id).to_owned(), *at)).collect()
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

        assert_eq!(decided, started("next", 1_200));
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
        let refused = Tried {
            failed: true,
            skipped_at: None,
        };
        let tries = Tries::from([(id("next"), refused)]);

        let decided = follow(&handed(), Some(&on("song", 179_000, true)), &tries, OVER);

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
            started("next", 183_000),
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

        assert_eq!(decided, started("next", 95_000));
    }

    #[test]
    fn a_skip_tells_the_speaker_to_move_on_once() {
        let skipped = Follow {
            skipped: true,
            ..handed()
        };
        let now = 400 * SECOND;
        let still = on("song", 60_000, true);

        assert_eq!(
            decide(&skipped, Some(&still), now),
            Followed::Skip { to: id("next") }
        );

        let told = Tried {
            failed: false,
            skipped_at: Some(now),
        };
        let told = &Tries::from([(id("next"), told)]);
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
            started("next", 400)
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
            started("next", 0),
            "the speaker was already there"
        );
    }

    #[test]
    fn a_track_that_was_taken_out_is_replaced_once_the_speaker_is_on_it() {
        let taken_out = Follow {
            wanted: Some(track("third")),
            ..holding(&["-next"])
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
    #[test]
    fn a_device_that_slept_writes_down_every_track_it_missed() {
        let three = || holding(&["a", "b", "c"]);
        let on_the_third = OVER + 2 * LONG + 40 * SECOND;

        let (all, then) = catch_up(three(), Some(&on("c", 40_000, true)), on_the_third);

        assert_eq!(
            all,
            wrote(&[("a", OVER), ("b", OVER + LONG), ("c", OVER + 2 * LONG)])
        );
        assert_eq!(then, None);

        let on_the_second = OVER + LONG + 5 * SECOND;
        let (all, _) = catch_up(three(), Some(&on("b", 5_000, true)), on_the_second);
        assert_eq!(all, wrote(&[("a", OVER), ("b", OVER + LONG)]));
    }

    #[test]
    fn a_track_that_went_by_is_over_before_the_one_that_plays() {
        // Someone skipped ahead in Spotify: "c" began when "b" should have.
        let now = OVER + LONG + 10 * SECOND;

        let (all, _) = catch_up(holding(&["a", "b", "c"]), Some(&on("c", 10_000, true)), now);

        assert_eq!(
            all,
            wrote(&[("a", OVER - LONG), ("b", OVER), ("c", OVER + LONG)]),
            "or the party would show one of them as playing now"
        );
    }

    #[test]
    fn a_speaker_that_fell_silent_after_all_it_held_played_all_of_it() {
        let now = OVER + 3 * LONG + 60 * SECOND;
        let all_three = wrote(&[("a", OVER), ("b", OVER + LONG), ("c", OVER + 2 * LONG)]);
        let ran_out = on("c", 0, false);
        let something_else = on("other", 50_000, true);

        for after in [None, Some(&ran_out), Some(&something_else)] {
            let (all, then) = catch_up(holding(&["a", "b", "c"]), after, now);
            assert_eq!((all, then), (all_three.clone(), None), "{after:?}");
        }
        let skipped = Follow {
            skipped: true,
            ..holding(&["a", "b", "c"])
        };
        assert_eq!(
            catch_up(skipped, None, now).0,
            all_three,
            "a skip nobody was awake to obey"
        );
    }

    #[test]
    fn a_speaker_that_fell_silent_half_way_is_started_from_there() {
        let now = OVER + LONG + 60 * SECOND;

        let (all, then) = catch_up(holding(&["a", "b", "c"]), None, now);

        assert_eq!(all, wrote(&[("a", OVER)]));
        assert_eq!(then, Some(Followed::Start), "b did not have the time");
    }

    #[test]
    fn something_else_that_began_before_the_tracks_were_through_is_waited_for() {
        let now = OVER + 3 * LONG;
        let long_one = on("other", 500_000, true);

        let decided = decide(&holding(&["a", "b"]), Some(&long_one), now);

        assert_eq!(
            decided,
            Followed::Look {
                at: now + LOOK_EVERY_LATER
            },
            "a listener put it on, and what the speaker holds comes after it"
        );
    }

    #[test]
    fn a_track_that_was_taken_out_is_passed_over_when_more_is_held() {
        let taken_out = holding(&["-a", "b"]);
        let now = OVER + SECOND;
        let on_a = on("a", 1_000, true);

        assert_eq!(
            decide(&taken_out, Some(&on_a), now),
            Followed::Skip { to: id("b") },
            "starting b would leave a second b in the speaker's queue"
        );
        let told = Tried {
            failed: false,
            skipped_at: Some(now),
        };
        let told = Tries::from([(id("b"), told)]);
        assert_eq!(
            follow(&taken_out, Some(&on_a), &told, now + SECOND),
            Followed::Look {
                at: now + 2 * SECOND
            }
        );
        assert_eq!(
            follow(&taken_out, Some(&on("b", 300, true)), &told, now + SECOND),
            started("b", 300)
        );
        assert_eq!(
            follow(&taken_out, Some(&on_a), &told, now + SPEAKER_LAG),
            Followed::Start
        );
    }

    #[test]
    fn a_track_that_was_taken_out_and_played_while_the_device_slept_is_not_written_down() {
        let now = OVER + 2 * LONG + 10 * SECOND;

        let (all, _) = catch_up(
            holding(&["-a", "b", "c"]),
            Some(&on("c", 10_000, true)),
            now,
        );
        assert_eq!(
            all,
            wrote(&[("b", OVER + LONG), ("c", OVER + 2 * LONG)]),
            "b still began when a was through"
        );

        let (all, then) = catch_up(
            holding(&["a", "-b", "c"]),
            Some(&on("b", 10_000, true)),
            OVER + LONG + 10 * SECOND,
        );
        assert_eq!(all, wrote(&[("a", OVER)]));
        assert_eq!(then, Some(Followed::Skip { to: id("c") }));
    }

    #[test]
    fn a_skip_that_lands_on_a_track_that_was_taken_out_skips_again() {
        let skipped = Follow {
            skipped: true,
            ..holding(&["-a", "b"])
        };
        let now = 400 * SECOND;
        let told = Tried {
            failed: false,
            skipped_at: Some(now),
        };
        let told = Tries::from([(id("a"), told)]);

        assert_eq!(
            follow(&skipped, Some(&on("a", 200, true)), &told, now + SECOND),
            Followed::Skip { to: id("b") }
        );
    }
}
