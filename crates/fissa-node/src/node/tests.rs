use std::net::{Ipv4Addr, Ipv6Addr, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use fissa_core::{TrackId, TrackInfo, Vote};

use std::path::PathBuf;

use super::*;
use crate::link::Limits;

mod forgetting;

/// A port nothing listens on right now, and that no other test was given.
///
/// A device binds its port a moment after the port is found. So the port
/// must not be one that the system gives to a socket that asks for none:
/// every device opens a few of those, and one of them would now and then
/// take a port that a test was just given. Then that test's device does not
/// start. The ports here are below the ones macOS and Linux give out by
/// themselves, and each is given once.
///
/// Two test runs at the same time start at different ports, by their
/// process id.
fn free_port() -> u16 {
    const FIRST: u32 = 15_000;
    const MANY: u32 = 15_000;
    static GIVEN: AtomicU32 = AtomicU32::new(0);
    let start = std::process::id().wrapping_mul(7_919);
    loop {
        let given = GIVEN.fetch_add(1, Ordering::Relaxed);
        let port = FIRST + start.wrapping_add(given) % MANY;
        let port = u16::try_from(port).expect("below 30000");
        // A device listens on the port over IPv4 or over IPv6, so both
        // have to be free.
        let free = UdpSocket::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
            && UdpSocket::bind((Ipv6Addr::LOCALHOST, port)).is_ok();
        if free {
            return port;
        }
    }
}

/// Settings for a device on this machine, and where to reach it. mDNS is
/// off: the test hands the address over, as an invite would.
pub(crate) fn on_this_machine() -> (Config, SocketAddr) {
    let port = free_port();
    let config = Config {
        network_id: [7; 32],
        bind: IrohConfig {
            bind_ip_v4: Ipv4Addr::LOCALHOST,
            bind_port_v4: port,
            bind_ip_v6: Ipv6Addr::LOCALHOST,
            bind_port_v6: free_port(),
        },
        mdns: false,
        store: None,
        links: Limits::default(),
    };
    (config, (Ipv4Addr::LOCALHOST, port).into())
}

/// A device on this machine, and where to reach it.
pub(crate) async fn device() -> (Node, SocketAddr) {
    let (config, address) = on_this_machine();
    let node = Node::start(SigningKey::generate(), config)
        .await
        .expect("the device starts");
    (node, address)
}

/// Waits until the party looks as asked, or gives up after half a minute.
pub(crate) async fn eventually(
    fissa: &Fissa,
    what: &str,
    looks_right: impl Fn(&Party) -> bool,
) -> Party {
    let mut changes = fissa.changes();
    let waited = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let party = fissa.party();
            if looks_right(&party) {
                return party;
            }
            changes.changed().await.expect("the party is still open");
        }
    })
    .await;
    waited.unwrap_or_else(|_| panic!("after 30 seconds, still not true: {what}"))
}

const SONG: &str = "4uLU6hMCjMI75M1A2tKUQC";

fn song() -> TrackId {
    TrackId(SONG.to_owned())
}

/// Adds a track for its first round, shown by its id.
pub(crate) fn add(id: &str) -> Action {
    Action::AddTrack {
        track: TrackId(id.to_owned()),
        round: 0,
        info: TrackInfo {
            name: id.to_owned(),
            artists: vec!["Someone".to_owned()],
            image: None,
            duration_ms: 200,
            explicit: false,
        },
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_says_which_port_it_listens_on() {
    let (node, address) = device().await;

    assert_eq!(node.port(), Some(address.port()));
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_share_one_party() {
    let (host, host_address) = device().await;
    let (guest, _) = device().await;
    guest
        .know(host.id(), [host_address])
        .await
        .expect("the invite is accepted");
    let topic = Topic::from([1; 32]);
    let roster = host.id();
    let at_host = host.join(topic, roster).await.expect("host joins");
    let at_guest = guest.join(topic, roster).await.expect("guest joins");

    at_host.act(add(SONG)).await.expect("the host adds a track");

    let seen = eventually(&at_guest, "the guest sees the host's track", |party| {
        party.queue.len() == 1
    })
    .await;
    assert_eq!(seen.queue[0].track, song());
    assert_eq!(seen.queue[0].added_by, host.id());

    at_guest
        .act(Action::Vote {
            track: song(),
            round: 0,
            vote: Vote::Up,
        })
        .await
        .expect("the guest votes");

    let seen = eventually(&at_host, "the host sees the guest's vote", |party| {
        party.queue.first().is_some_and(|queued| queued.score == 1)
    })
    .await;
    assert_eq!(seen.balance(&host.id()), 51, "the vote paid the host");
    assert_eq!(seen, at_guest.party(), "both devices see the same party");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_joins_late_catches_up() {
    let (host, host_address) = device().await;
    let topic = Topic::from([2; 32]);
    let roster = host.id();
    let at_host = host.join(topic, roster).await.expect("host joins");
    for id in ["first", "second", "third"] {
        at_host.act(add(id)).await.expect("the host adds a track");
    }

    let (guest, _) = device().await;
    guest
        .know(host.id(), [host_address])
        .await
        .expect("the invite is accepted");
    let at_guest = guest.join(topic, roster).await.expect("guest joins");

    let seen = eventually(&at_guest, "the guest has all three tracks", |party| {
        party.queue.len() == 3
    })
    .await;
    assert_eq!(seen, at_host.party());
}

/// A device that listens on every interface and announces itself by mDNS,
/// as the app does.
async fn device_on_the_network(network_id: [u8; 32]) -> Node {
    let config = Config {
        network_id,
        bind: IrohConfig::default(),
        mdns: true,
        store: None,
        links: Limits::default(),
    };
    Node::start(SigningKey::generate(), config)
        .await
        .expect("the device starts")
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_find_each_other_without_an_address() {
    // A network of its own, so a real Fissa on this Wi-Fi is not in the test.
    let network_id = *Hash::digest(format!("test {}", now())).as_bytes();
    let host = device_on_the_network(network_id).await;
    let guest = device_on_the_network(network_id).await;
    let topic = Topic::from([3; 32]);
    let roster = host.id();
    let at_host = host.join(topic, roster).await.expect("host joins");
    let at_guest = guest.join(topic, roster).await.expect("guest joins");

    at_host.act(add(SONG)).await.expect("the host adds a track");

    let seen = eventually(&at_guest, "the guest sees the host's track", |party| {
        party.queue.len() == 1
    })
    .await;
    assert_eq!(seen, at_host.party());
}

/// An empty folder for one test, removed again when the test is done.
pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    pub(crate) fn new() -> Self {
        let name = format!(
            "fissa-test-{}",
            SigningKey::generate().verifying_key().to_hex()
        );
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).expect("a folder for the test");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_restarts_keeps_its_party_and_continues_its_log() {
    let folder = Folder::new();
    let key = SigningKey::generate();
    let topic = Topic::from([4; 32]);
    let roster = key.verifying_key();
    let start = || async {
        let (mut config, _) = on_this_machine();
        config.store = Some(folder.0.join("fissa.sqlite"));
        Node::start(key.clone(), config)
            .await
            .expect("the device starts")
    };

    let before = {
        let node = start().await;
        let fissa = node.join(topic, roster).await.expect("joins");
        fissa.act(add("first")).await.expect("adds a track");
        fissa.act(add("second")).await.expect("adds a track");
        fissa.party()
    };

    let node = start().await;
    let fissa = node.join(topic, roster).await.expect("joins again");
    assert_eq!(fissa.party(), before, "the party is as it was left");
    let third = fissa.act(add("third")).await.expect("the log continues");
    assert_eq!(
        third.seq, 2,
        "after the two entries from before the restart"
    );
    assert_eq!(fissa.party().queue.len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_and_joining_again_keeps_the_party() {
    let (node, _) = device().await;
    let topic = Topic::from([5; 32]);
    let roster = node.id();
    let first = node.join(topic, roster).await.expect("joins");
    first.act(add("first")).await.expect("adds a track");
    drop(first);

    let again = node.join(topic, roster).await.expect("joins again");

    assert_eq!(again.party().queue.len(), 1);
    again.act(add("second")).await.expect("the log continues");
    assert_eq!(again.party().queue.len(), 2);
}
