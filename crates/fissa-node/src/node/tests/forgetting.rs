//! A party that a device deletes, and a device that joins that party again.

use super::*;

/// A title no other test uses, to look for in what a device keeps.
const TITLE: &str = "A made-up song only this test adds";

fn titled(id: &str) -> Action {
    Action::AddTrack {
        track: TrackId(id.to_owned()),
        round: 0,
        info: TrackInfo {
            name: TITLE.to_owned(),
            artists: vec!["Someone".to_owned()],
            image: None,
            duration_ms: 200,
            explicit: false,
        },
    }
}

/// How many entries of a party a device has in its store, of the members
/// named. It asks for the logs themselves, not for what the topic lists.
async fn holds(node: &Node, topic: &Topic, members: &[VerifyingKey]) -> usize {
    let mut count = 0;
    for member in members {
        let mut entries = LogStore::<AnyOperation, _, Topic, _, _>::log_entries(
            &node.store,
            member,
            topic,
            None,
            None,
        )
        .expect("the store answers");
        while let Some(entry) = entries.next().await {
            entry.expect("the entry reads");
            count += 1;
        }
    }
    count
}

/// Two devices that know where the other is.
async fn two_devices() -> (Node, Node) {
    let (host, host_address) = device().await;
    let (guest, guest_address) = device().await;
    guest
        .know(host.id(), [host_address])
        .await
        .expect("the address is known");
    host.know(guest.id(), [guest_address])
        .await
        .expect("the address is known");
    (host, guest)
}

/// Waits until a device that joined a party again may write.
async fn writes_again(fissa: &Fissa) {
    let mut back = fissa.back();
    tokio::time::timeout(Duration::from_secs(30), back.wait_for(|back| *back))
        .await
        .expect("after 30 seconds, the device still waits for its own log")
        .expect("the party is still open");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_party_that_is_forgotten_is_gone_from_the_store_of_that_device_only() {
    let (host, guest) = two_devices().await;
    let topic = Topic::from([20; 32]);
    let everyone = [host.id(), guest.id()];
    let at_host = host.join(topic, host.id()).await.expect("host joins");
    let at_guest = guest.join(topic, host.id()).await.expect("guest joins");
    at_host.act(titled("one")).await.expect("the host adds");
    at_guest.act(titled("two")).await.expect("the guest adds");
    eventually(&at_guest, "the guest has both tracks", |party| {
        party.queue.len() == 2
    })
    .await;
    eventually(&at_host, "the host has both tracks", |party| {
        party.queue.len() == 2
    })
    .await;
    assert_eq!(holds(&guest, &topic, &everyone).await, 2);
    assert_eq!(guest.held().await.expect("the store answers"), [topic]);

    at_guest.close().await;
    guest.forget(topic).await.expect("the party is deleted");

    assert_eq!(
        holds(&guest, &topic, &everyone).await,
        0,
        "no entry is left"
    );
    assert_eq!(guest.held().await.expect("the store answers"), []);
    assert_eq!(
        guest.newest(&topic, u64::MAX).await.expect("it answers"),
        None
    );
    assert!(
        matches!(at_guest.act(titled("three")).await, Err(Error::Left)),
        "a party that is closed takes nothing more"
    );
    assert_eq!(
        holds(&host, &topic, &everyone).await,
        2,
        "the other device keeps its own"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn forgetting_one_party_leaves_the_other_as_it_was() {
    let (node, _) = device().await;
    let (gone, stays) = (Topic::from([21; 32]), Topic::from([22; 32]));
    let first = node.join(gone, node.id()).await.expect("joins");
    let second = node.join(stays, node.id()).await.expect("joins");
    first.act(add("gone")).await.expect("adds a track");
    second.act(add("first")).await.expect("adds a track");
    second.act(add("second")).await.expect("adds a track");
    let before = second.party();

    first.close().await;
    node.forget(gone).await.expect("the party is deleted");

    assert_eq!(second.party(), before);
    assert_eq!(node.held().await.expect("the store answers"), [stays]);
    assert_eq!(holds(&node, &stays, &[node.id()]).await, 2);
    assert!(!second.waits());
    let third = second.act(add("third")).await.expect("the log continues");
    assert_eq!(third.seq, 2);
    drop(second);
    let again = node.join(stays, node.id()).await.expect("joins again");
    assert_eq!(again.party().queue.len(), 3, "read back from the store");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_deleted_a_party_gets_its_own_log_back_and_goes_on_from_its_end() {
    let (host, guest) = two_devices().await;
    let topic = Topic::from([23; 32]);
    let at_host = host.join(topic, host.id()).await.expect("host joins");
    let at_guest = guest.join(topic, host.id()).await.expect("guest joins");
    at_host
        .act(add("of-the-host"))
        .await
        .expect("the host adds");
    at_guest.act(add("first")).await.expect("the guest adds");
    at_guest.act(add("second")).await.expect("the guest adds");
    eventually(&at_host, "the host has the guest's tracks", |party| {
        party.queue.len() == 3
    })
    .await;
    at_guest.close().await;
    drop(at_guest);
    guest.forget(topic).await.expect("the party is deleted");

    let again = guest.join(topic, host.id()).await.expect("joins again");
    assert_eq!(again.party().queue, [], "nothing of the party is left here");
    writes_again(&again).await;

    let third = again.act(add("third")).await.expect("the guest adds");
    assert_eq!(
        third.seq, 2,
        "after the two entries it wrote before it deleted them"
    );
    let seen = eventually(&at_host, "the host takes the new entry", |party| {
        party.queue.len() == 4
    })
    .await;
    assert_eq!(at_host.stored_of(&guest.id()).await, 3, "one log, no fork");
    let back = eventually(&again, "the guest has the whole party again", |party| {
        party.queue.len() == 4
    })
    .await;
    assert_eq!(back, seen, "its own earlier tracks came back with the rest");
    assert_eq!(
        guest.left.of(&topic),
        None,
        "nothing is kept once it is back"
    );
}

/// A device that keeps what it has in a folder, so that a test can stop it
/// and start it again. A device that is stopped is out of reach for sure.
struct Kept {
    folder: Folder,
    key: SigningKey,
}

impl Kept {
    fn new() -> Self {
        Self {
            folder: Folder::new(),
            key: SigningKey::generate(),
        }
    }

    async fn start(&self) -> (Node, SocketAddr) {
        let (mut config, address) = on_this_machine();
        config.store = Some(self.folder.0.join("fissa.sqlite"));
        let node = Node::start(self.key.clone(), config)
            .await
            .expect("the device starts");
        (node, address)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_joins_again_writes_nothing_before_the_party_is_back() {
    let (host, guest) = (Kept::new(), Kept::new());
    let topic = Topic::from([24; 32]);
    let owner = host.key.verifying_key();
    {
        let (host, host_address) = host.start().await;
        let (guest, _) = guest.start().await;
        guest
            .know(host.id(), [host_address])
            .await
            .expect("the address is known");
        let at_host = host.join(topic, owner).await.expect("host joins");
        at_host
            .act(add("of-the-host"))
            .await
            .expect("the host adds");
        let at_guest = guest.join(topic, owner).await.expect("guest joins");
        eventually(&at_guest, "the guest has the party", |party| {
            party.queue.len() == 1
        })
        .await;
        at_guest.act(add("first")).await.expect("the guest adds");
        eventually(&at_host, "the host has the guest's track", |party| {
            party.queue.len() == 2
        })
        .await;
        at_guest.close().await;
        guest.forget(topic).await.expect("the party is deleted");
        // Both apps stop here.
    }

    // The guest's app starts again: it still knows it wrote in that party.
    let (guest, _) = guest.start().await;
    let again = guest.join(topic, owner).await.expect("joins again");
    assert!(again.waits());
    assert!(
        matches!(again.act(add("too-early")).await, Err(Error::NotBack)),
        "a new start of its log would fork it"
    );
    tokio::time::sleep(PATIENCE + Duration::from_secs(1)).await;
    assert!(
        again.waits(),
        "no device brought the party: it keeps waiting"
    );

    let (host, host_address) = host.start().await;
    guest
        .know(host.id(), [host_address])
        .await
        .expect("the address is known");
    let at_host = host.join(topic, owner).await.expect("host is back");
    writes_again(&again).await;
    let second = again.act(add("second")).await.expect("the guest adds");
    assert_eq!(second.seq, 1);
    eventually(&at_host, "the host takes the new entry", |party| {
        party.queue.len() == 3
    })
    .await;
    assert_eq!(at_host.stored_of(&guest.id()).await, 2, "one log, no fork");
}

#[tokio::test(flavor = "multi_thread")]
async fn entries_that_never_left_the_device_are_given_up_and_its_log_goes_on_from_what_came_back() {
    let host = Kept::new();
    let topic = Topic::from([25; 32]);
    let owner = host.key.verifying_key();
    let (guest, _) = device().await;
    let at_guest = {
        let (host, host_address) = host.start().await;
        guest
            .know(host.id(), [host_address])
            .await
            .expect("the address is known");
        let at_host = host.join(topic, owner).await.expect("host joins");
        at_host
            .act(add("of-the-host"))
            .await
            .expect("the host adds");
        let at_guest = guest.join(topic, owner).await.expect("guest joins");
        at_guest.act(add("reached-the-host")).await.expect("adds");
        eventually(&at_host, "the host has the guest's track", |party| {
            party.queue.len() == 2
        })
        .await;
        at_guest
        // The host's app stops here: what the guest does next reaches no
        // device.
    };
    at_guest.act(add("stayed-here")).await.expect("adds");
    at_guest.close().await;
    drop(at_guest);
    guest.forget(topic).await.expect("the party is deleted");
    assert_eq!(guest.left.of(&topic).map(|end| end.0), Some(1));

    let (host, host_address) = host.start().await;
    guest
        .know(host.id(), [host_address])
        .await
        .expect("the address is known");
    let at_host = host.join(topic, owner).await.expect("host is back");
    let again = guest.join(topic, owner).await.expect("joins again");
    assert!(again.waits());
    writes_again(&again).await;

    assert_eq!(again.party().queue.len(), 2, "what the host had came back");
    let next = again.act(add("new")).await.expect("the guest adds");
    assert_eq!(next.seq, 1, "in the place of the entry that is lost");
    let seen = eventually(&at_host, "the host takes the new entry", |party| {
        party.queue.len() == 3
    })
    .await;
    assert_eq!(seen, again.party());
    assert_eq!(at_host.stored_of(&guest.id()).await, 2, "one log, no fork");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_device_keeps_of_a_deleted_party_names_no_party_and_no_track() {
    let folder = Folder::new();
    let key = SigningKey::generate();
    let topic = Topic::from([26; 32]);
    let (mut config, _) = on_this_machine();
    config.store = Some(folder.0.join("fissa.sqlite"));
    let node = Node::start(key, config).await.expect("the device starts");
    let fissa = node.join(topic, node.id()).await.expect("joins");
    fissa.act(titled("one")).await.expect("adds a track");
    fissa.close().await;
    drop(fissa);

    node.forget(topic).await.expect("the party is deleted");

    let kept = std::fs::read_to_string(folder.0.join("fissa.left")).expect("one line is kept");
    assert_eq!(kept.lines().count(), 1, "{kept}");
    assert!(!kept.contains(&topic.to_hex()), "{kept}");
    assert!(!kept.contains(&node.id().to_hex()), "{kept}");
    assert!(!kept.contains(TITLE), "{kept}");
    assert!(kept.contains(" 0 "), "the place of its last entry: {kept}");
    // The node still runs: the bytes are gone now, not at some later time.
    for file in ["fissa.sqlite", "fissa.sqlite-wal"] {
        let bytes = std::fs::read(folder.0.join(file)).expect("the file reads");
        let found = bytes
            .windows(TITLE.len())
            .any(|window| window == TITLE.as_bytes());
        assert!(!found, "the title is still in the bytes of {file}");
    }
}
