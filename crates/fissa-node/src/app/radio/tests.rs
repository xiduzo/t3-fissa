use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;

use super::super::tests::{app, eventually, song};
use super::super::App;
use super::*;

/// How long a test waits for a command that should come.
const PATIENCE: Duration = Duration::from_secs(30);

/// A moment that does not come for another day.
fn later(now: Instant, seconds: u64) -> Instant {
    now + Duration::from_secs(seconds)
}

#[test]
fn a_phone_is_not_asked_for_again_while_its_connection_opens() {
    let mut dials = Dials::default();
    let now = Instant::now();

    assert!(dials.wants("phone", 0, 4, now));
    assert!(!dials.wants("phone", 0, 4, later(now, 1)));

    // The native side never said what came of it.
    assert!(dials.wants("phone", 0, 4, later(now, 31)));
}

#[test]
fn no_more_connections_are_asked_for_than_links_are_kept() {
    let mut dials = Dials::default();
    let now = Instant::now();

    assert!(dials.wants("first", 2, 4, now));
    assert!(dials.wants("second", 2, 4, now));
    assert!(!dials.wants("third", 2, 4, now), "two open and two opening");

    dials.opened("first");
    assert!(
        !dials.wants("third", 3, 4, now),
        "three open and one opening"
    );
    dials.failed("second", now);
    assert!(dials.wants("third", 3, 4, now));
}

#[test]
fn a_phone_is_left_alone_for_a_while_after_its_link_ended() {
    let now = Instant::now();
    let left_alone_for = |why| {
        let mut dials = Dials::default();
        dials.rests("phone", why, now);
        (0..=3_600)
            .find(|seconds| dials.wants("phone", 0, 4, later(now, *seconds)))
            .expect("it is asked for again within the hour")
    };

    assert_eq!(left_alone_for(Why::Closed), 5, "the connection broke");
    assert_eq!(left_alone_for(Why::Stalled), 5);
    assert_eq!(left_alone_for(Why::OnNetwork), 60, "the network has it");
    assert_eq!(left_alone_for(Why::Duplicate), 60);
    assert_eq!(left_alone_for(Why::Full), 60);
    assert_eq!(left_alone_for(Why::Broken), 60);
    assert_eq!(left_alone_for(Why::Removed), 600, "it will not get better");
    assert_eq!(left_alone_for(Why::Version), 600);
}

#[test]
fn a_connection_that_failed_to_open_is_asked_for_again_a_little_later() {
    let mut dials = Dials::default();
    let now = Instant::now();
    assert!(dials.wants("phone", 0, 4, now));

    dials.failed("phone", later(now, 2));

    assert!(!dials.wants("phone", 0, 4, later(now, 6)));
    assert!(dials.wants("phone", 0, 4, later(now, 7)));
}

#[test]
fn the_tag_of_a_member_names_the_party_and_the_member_and_gives_neither_away() {
    let party = Topic::from([9; 32]);
    let other_party = Topic::from([8; 32]);
    let (ann, bo) = (
        p2panda_core::SigningKey::generate().verifying_key(),
        p2panda_core::SigningKey::generate().verifying_key(),
    );

    assert_eq!(party_tag(&party).len(), 16);
    assert_eq!(member_tag(&party, &ann).len(), 8);
    assert_ne!(party_tag(&party), party_tag(&other_party));
    assert_ne!(member_tag(&party, &ann), member_tag(&party, &bo));
    assert_ne!(
        member_tag(&party, &ann),
        member_tag(&other_party, &ann),
        "a member is not followed from party to party"
    );
    assert!(!party.to_hex().contains(&party_tag(&party)));
    assert!(!ann.to_hex().contains(&member_tag(&party, &ann)));
}

/// The tag a phone was asked to announce, and that it was asked to look
/// for its party.
fn announced(app: &App) -> String {
    let Some(Command::Advertise { tag }) = app.radio_next(PATIENCE) else {
        panic!("the radio is asked to announce");
    };
    assert_eq!(
        app.radio_next(PATIENCE),
        Some(Command::Scan {
            party: tag[..16].to_owned()
        })
    );
    tag
}

fn nothing_is_asked(app: &App) -> bool {
    app.radio_next(Duration::ZERO).is_none()
}

#[test]
fn a_radio_is_asked_to_announce_and_look_while_it_is_on_and_in_a_party() {
    let (app, _) = app();

    app.radio(RadioEvent::State { on: true });
    assert!(nothing_is_asked(&app), "there is no party to announce");

    app.host(None).expect("the party starts");
    let tag = announced(&app);
    assert_eq!(tag.len(), 24);

    app.radio(RadioEvent::State { on: false });
    assert!(nothing_is_asked(&app), "there is no radio to ask");
    app.radio(RadioEvent::State { on: true });
    assert_eq!(announced(&app), tag);

    app.leave(true);
    assert_eq!(app.radio_next(PATIENCE), Some(Command::Quiet));
    assert!(nothing_is_asked(&app));
}

#[test]
fn a_connection_outside_a_party_is_to_be_closed() {
    let (app, _) = app();
    app.radio(RadioEvent::State { on: true });

    app.radio(RadioEvent::Opened {
        link: 1,
        device: "a phone".to_owned(),
        dialed: false,
    });

    let mut buffer = [0; 64];
    assert_eq!(app.link_next(1, &mut buffer, PATIENCE), Pulled::Over);
    assert!(!app.link_received(1, b"hello"));
}

/// Two radios with one connection between them: what one phone has for
/// the other is fetched and handed over, as the native side does it.
pub(in crate::app) struct Air {
    gone: Arc<AtomicBool>,
    carriers: Vec<thread::JoinHandle<()>>,
}

impl Air {
    fn between(one: (&Arc<App>, u64), other: (&Arc<App>, u64)) -> Self {
        let gone = Arc::new(AtomicBool::new(false));
        let carriers = [(one, other), (other, one)]
            .into_iter()
            .map(|((from, from_link), (to, to_link))| {
                let (from, to) = (Arc::clone(from), Arc::clone(to));
                let gone = Arc::clone(&gone);
                thread::spawn(move || {
                    // A radio hands over less at a time than a frame is long.
                    let mut buffer = [0; 61];
                    while !gone.load(Ordering::Relaxed) {
                        let wait = Duration::from_millis(20);
                        match from.link_next(from_link, &mut buffer, wait) {
                            Pulled::Bytes(count) => {
                                if !to.link_received(to_link, &buffer[..count]) {
                                    break;
                                }
                            }
                            Pulled::Nothing => {}
                            Pulled::Over => break,
                        }
                    }
                    // The connection closes, and both radios say so.
                    from.radio(RadioEvent::Closed { link: from_link });
                    to.radio(RadioEvent::Closed { link: to_link });
                })
            })
            .collect();
        Self { gone, carriers }
    }

    /// Waits until the connection is closed.
    fn closes(mut self) {
        for carrier in self.carriers.drain(..) {
            carrier.join().expect("the bytes were carried");
        }
    }
}

impl Drop for Air {
    fn drop(&mut self) {
        self.gone.store(true, Ordering::Relaxed);
        for carrier in self.carriers.drain(..) {
            let _ = carrier.join();
        }
    }
}

/// Opens a connection between two phones as their radios would, with
/// nobody having asked for it.
pub(in crate::app) fn connected(dialer: &Arc<App>, answerer: &Arc<App>) -> Air {
    static CONNECTIONS: AtomicU64 = AtomicU64::new(100);
    let (ours, theirs) = (
        CONNECTIONS.fetch_add(1, Ordering::Relaxed),
        CONNECTIONS.fetch_add(1, Ordering::Relaxed),
    );
    dialer.radio(RadioEvent::Opened {
        link: ours,
        device: "the phone that answered".to_owned(),
        dialed: true,
    });
    answerer.radio(RadioEvent::Opened {
        link: theirs,
        device: "the phone that dialed".to_owned(),
        dialed: false,
    });
    Air::between((dialer, ours), (answerer, theirs))
}

#[test]
fn two_phones_that_see_each_other_link_and_share_the_party() {
    // Neither phone knows where the other is on a network.
    let (host, _) = app();
    let (guest, _) = app();
    let (host, guest) = (Arc::new(host), Arc::new(guest));
    let invite = host.host(Some("Kitchen")).expect("the party starts");
    host.add(song("first")).expect("the host adds a track");
    guest.join(&invite).expect("the guest joins");
    host.radio(RadioEvent::State { on: true });
    guest.radio(RadioEvent::State { on: true });
    let (host_tag, guest_tag) = (announced(&host), announced(&guest));

    // The guest's radio sees the host's phone, and its own echo.
    guest.radio(RadioEvent::Seen {
        device: "echo".to_owned(),
        tag: guest_tag.clone(),
    });
    assert!(
        nothing_is_asked(&guest),
        "a phone does not connect to itself"
    );
    guest.radio(RadioEvent::Seen {
        device: "host phone".to_owned(),
        tag: host_tag.clone(),
    });
    assert_eq!(
        guest.radio_next(PATIENCE),
        Some(Command::Open {
            device: "host phone".to_owned()
        })
    );

    // The radios open the connection, each under a number of its own.
    guest.radio(RadioEvent::Opened {
        link: 7,
        device: "host phone".to_owned(),
        dialed: true,
    });
    host.radio(RadioEvent::Opened {
        link: 3,
        device: "guest phone".to_owned(),
        dialed: false,
    });
    let air = Air::between((&guest, 7), (&host, 3));

    eventually(&guest, "the guest has the host's track", |view| {
        view.queue.len() == 1
    });
    guest.add(song("second")).expect("the guest adds a track");
    eventually(&host, "the host has the guest's track", |view| {
        view.queue.len() == 2
    });

    // A member who is linked is not asked for again, under any name.
    guest.radio(RadioEvent::Seen {
        device: "host phone, renamed".to_owned(),
        tag: host_tag,
    });
    host.radio(RadioEvent::Seen {
        device: "guest phone, as the host sees it".to_owned(),
        tag: guest_tag,
    });
    assert!(nothing_is_asked(&guest));
    assert!(nothing_is_asked(&host));

    // The host leaves: its radio is told to stop, and the connection ends.
    host.leave(true);
    assert_eq!(host.radio_next(PATIENCE), Some(Command::Quiet));
    air.closes();
    let mut buffer = [0; 64];
    assert_eq!(guest.link_next(7, &mut buffer, PATIENCE), Pulled::Over);
}

#[test]
fn a_phone_of_another_party_is_not_asked_for() {
    let (mine, _) = app();
    let (other, _) = app();
    mine.host(None).expect("the party starts");
    other.host(None).expect("the other party starts");
    mine.radio(RadioEvent::State { on: true });
    other.radio(RadioEvent::State { on: true });
    let (_, theirs) = (announced(&mine), announced(&other));

    mine.radio(RadioEvent::Seen {
        device: "a phone".to_owned(),
        tag: theirs,
    });
    mine.radio(RadioEvent::Seen {
        device: "another phone".to_owned(),
        tag: "not a tag".to_owned(),
    });

    assert!(nothing_is_asked(&mine));
}

#[test]
fn what_the_radio_reports_reads_from_json_and_what_it_is_asked_writes_to_it() {
    let read = |text: &str| serde_json::from_str::<RadioEvent>(text).expect("an event");
    assert_eq!(
        read(r#"{"event":"state","on":true}"#),
        RadioEvent::State { on: true }
    );
    assert_eq!(
        read(r#"{"event":"seen","device":"A1","tag":"00ff"}"#),
        RadioEvent::Seen {
            device: "A1".to_owned(),
            tag: "00ff".to_owned()
        }
    );
    assert_eq!(
        read(r#"{"event":"opened","link":12,"device":"A1","dialed":false}"#),
        RadioEvent::Opened {
            link: 12,
            device: "A1".to_owned(),
            dialed: false
        }
    );
    assert_eq!(
        read(r#"{"event":"closed","link":12}"#),
        RadioEvent::Closed { link: 12 }
    );
    assert_eq!(
        read(r#"{"event":"failed","device":"A1"}"#),
        RadioEvent::Failed {
            device: "A1".to_owned()
        }
    );

    let written = |command: &Command| serde_json::to_string(command).expect("a command");
    assert_eq!(
        written(&Command::Advertise {
            tag: "00ff".to_owned()
        }),
        r#"{"do":"advertise","tag":"00ff"}"#
    );
    assert_eq!(
        written(&Command::Scan {
            party: "00".to_owned()
        }),
        r#"{"do":"scan","party":"00"}"#
    );
    assert_eq!(written(&Command::Quiet), r#"{"do":"quiet"}"#);
    assert_eq!(
        written(&Command::Open {
            device: "A1".to_owned()
        }),
        r#"{"do":"open","device":"A1"}"#
    );
}
