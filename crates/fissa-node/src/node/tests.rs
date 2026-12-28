use std::net::{Ipv4Addr, Ipv6Addr, UdpSocket};
use std::time::Duration;

use fissa_core::{TrackId, TrackInfo, Vote};

use super::*;

/// A port nothing listens on right now.
fn free_port() -> u16 {
    UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|socket| socket.local_addr())
        .expect("a free port on this machine")
        .port()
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
        },
    }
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
    let roster = Roster::new(host.id());
    let at_host = host.join(topic, roster.clone()).await.expect("host joins");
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
    let roster = Roster::new(host.id());
    let at_host = host.join(topic, roster.clone()).await.expect("host joins");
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
    let roster = Roster::new(host.id());
    let at_host = host.join(topic, roster.clone()).await.expect("host joins");
    let at_guest = guest.join(topic, roster).await.expect("guest joins");

    at_host.act(add(SONG)).await.expect("the host adds a track");

    let seen = eventually(&at_guest, "the guest sees the host's track", |party| {
        party.queue.len() == 1
    })
    .await;
    assert_eq!(seen, at_host.party());
}
