use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use fissa_node::app::{Command, Pulled};

use super::radio::{
    fissa_link_next, fissa_link_received, fissa_radio_next, COMMAND_MAX, TOO_SMALL,
};
use super::*;

/// How long the test waits for something that should happen, in
/// milliseconds. Long, so that a slow machine passes too.
const PATIENCE_MS: u32 = 30_000;

fn answer(op: &str, request: Option<Value>) -> Value {
    let request = request.map(|request| request.to_string());
    serde_json::from_str(&call(op, request.as_deref())).expect("an answer is JSON")
}

/// Spending and duels, in a party of one where `track` waits and nobody
/// plays: a spend is sent and waits for a player.
fn the_shop_through_the_door(track: &str) {
    let boost = json!({ "what": "boost", "track": track });
    assert_eq!(answer("spend", Some(boost)), json!({ "value": null }));
    assert_eq!(
        answer("spend", Some(json!({ "what": "extraSpot" }))),
        json!({ "value": null })
    );
    assert_eq!(
        answer("spend", Some(json!({ "what": "shield" })))["code"],
        "no-track"
    );
    assert_eq!(
        answer("spend", Some(json!({ "what": "duel", "track": track })))["code"],
        "nothing-after"
    );
    assert_eq!(
        answer("spend", Some(json!({ "what": "everything" })))["code"],
        "bad-request"
    );
    assert_eq!(
        answer("duelVote", Some(json!({ "duel": "none", "pick": track })))["code"],
        "duel-closed"
    );

    let view = &answer("view", None)["value"];
    assert_eq!(
        view["shop"]["pending"][0],
        json!({ "id": view["shop"]["pending"][0]["id"], "what": "boost", "price": 10, "track": track })
    );
    assert_eq!(view["shop"]["pending"][1]["what"], "extraSpot");
    assert_eq!(view["shop"]["spends"], json!([]));
    let cut = &view["shop"]["offers"][1];
    assert_eq!(
        (&cut["what"], &cut["price"]),
        (&json!("cutTheLine"), &json!(40))
    );
    assert_eq!(cut["available"], false, "25 of the 50 points are promised");
    assert_eq!(cut["whyNot"], "not-enough-points");
    assert_eq!(view["queue"][0]["tags"], json!([]));
    assert_eq!(view["queue"][0]["boost"], 0);
    assert_eq!(view["duels"]["open"], Value::Null);
    assert_eq!(
        view["duels"]["coming"],
        Value::Null,
        "one waiting track has nothing to duel"
    );
    assert_eq!(view["duels"]["last"], Value::Null);
    assert_eq!(view["duels"]["streak"], 0);
}

/// The next thing the node asks of the radio, fetched as the native side
/// fetches it. `None` when nothing is asked within the wait.
fn asked(timeout_ms: u32) -> Option<Value> {
    let mut command = [0_u8; COMMAND_MAX];
    // SAFETY: the buffer is ours and as long as we say.
    let count = unsafe { fissa_radio_next(command.as_mut_ptr(), command.len(), timeout_ms) };
    let count = usize::try_from(count).expect("the node runs and the buffer is large enough");
    (count > 0).then(|| serde_json::from_slice(&command[..count]).expect("a command is JSON"))
}

/// What the node has for a connection, fetched as the native side fetches
/// it: how many bytes, 0 for none yet, -1 when the link is over.
fn fetched(link: u64, into: &mut [u8], timeout_ms: u32) -> isize {
    // SAFETY: the buffer is ours and as long as we say.
    unsafe { fissa_link_next(link, into.as_mut_ptr(), into.len(), timeout_ms) }
}

/// Hands the node bytes that arrived on a connection, as the native side
/// does. 0, or -1 when the link is over.
fn arrived(link: u64, bytes: &[u8]) -> i32 {
    // SAFETY: the bytes are ours and as many as we say.
    unsafe { fissa_link_received(link, bytes.as_ptr(), bytes.len()) }
}

fn told_the_radio(event: Value) {
    assert_eq!(answer("radio", Some(event)), json!({ "value": null }));
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let gives_up = Instant::now() + Duration::from_millis(u64::from(PATIENCE_MS));
    while !is_so() {
        assert!(Instant::now() < gives_up, "still not true: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Another phone in the room: a node of its own, on no network this one is
/// on. The test is both phones' radios.
fn another_phone(invite: &str) -> Arc<App> {
    let mut settings = Settings::for_the_app(None);
    settings.mdns = false;
    settings.network_id = [3; 32];
    let phone = App::start(settings).expect("the other phone starts");
    phone
        .join(&invite.parse().expect("an invite"))
        .expect("the other phone joins");
    Arc::new(phone)
}

/// The radio, in a party of one that `invite` leads to: the node asks the
/// radio to announce and look, another phone is seen and connected, and the
/// bytes of the link cross the door both ways until both phones have the
/// same party.
fn the_radio_through_the_door(invite: &str) {
    assert_eq!(asked(0), None, "no radio was reported on");
    assert_eq!(
        answer("radio", Some(json!({ "event": "dance" })))["code"],
        "bad-request"
    );
    told_the_radio(json!({ "event": "state", "on": true }));
    let announce = asked(PATIENCE_MS).expect("the radio is asked to announce");
    let tag = announce["tag"].as_str().expect("a tag");
    assert_eq!(announce, json!({ "do": "advertise", "tag": tag }));
    assert_eq!(tag.len(), 24);
    assert_eq!(
        asked(PATIENCE_MS),
        Some(json!({ "do": "scan", "party": &tag[..16] }))
    );

    // The other phone announces the same party, and this phone's radio
    // sees it.
    let other = another_phone(invite);
    other.radio(RadioEvent::State { on: true });
    let Some(Command::Advertise { tag: theirs }) =
        other.radio_next(Duration::from_millis(u64::from(PATIENCE_MS)))
    else {
        panic!("the other phone's radio is asked to announce");
    };
    assert_eq!(theirs[..16], tag[..16], "one party, one tag");
    told_the_radio(json!({ "event": "seen", "device": "B2", "tag": theirs }));

    // A buffer that is too small loses nothing.
    let mut small = [0_u8; 4];
    // SAFETY: the buffer is ours and as long as we say.
    let refused = unsafe { fissa_radio_next(small.as_mut_ptr(), small.len(), 0) };
    assert_eq!(refused, TOO_SMALL);
    // SAFETY: a null buffer is allowed, and holds nothing.
    let refused = unsafe { fissa_radio_next(std::ptr::null_mut(), 0, 0) };
    assert_eq!(refused, TOO_SMALL);
    assert_eq!(asked(0), Some(json!({ "do": "open", "device": "B2" })));
    assert_eq!(asked(0), None);

    // Both radios report the connection, each under a number of its own.
    told_the_radio(json!({ "event": "opened", "link": 41, "device": "B2", "dialed": true }));
    other.radio(RadioEvent::Opened {
        link: 9,
        device: "A1".to_owned(),
        dialed: false,
    });
    let gone = Arc::new(AtomicBool::new(false));
    let out = thread::spawn({
        let (other, gone) = (Arc::clone(&other), Arc::clone(&gone));
        move || {
            // Less at a time than a frame is long.
            let mut buffer = [0_u8; 53];
            while !gone.load(Ordering::Relaxed) {
                let count = fetched(41, &mut buffer, 20);
                let Ok(count) = usize::try_from(count) else {
                    break;
                };
                if count > 0 && !other.link_received(9, &buffer[..count]) {
                    break;
                }
            }
        }
    });
    let back = thread::spawn({
        let (other, gone) = (Arc::clone(&other), Arc::clone(&gone));
        move || {
            let mut buffer = [0_u8; 53];
            while !gone.load(Ordering::Relaxed) {
                match other.link_next(9, &mut buffer, Duration::from_millis(20)) {
                    Pulled::Bytes(count) => {
                        if arrived(41, &buffer[..count]) != 0 {
                            break;
                        }
                    }
                    Pulled::Nothing => {}
                    Pulled::Over => break,
                }
            }
        }
    });

    until("the other phone has the party and its two members", || {
        let view = other.view();
        view.name == "Balcony" && view.members.len() == 2
    });
    until("this phone sees the other one join", || {
        answer("view", None)["value"]["members"]
            .as_array()
            .is_some_and(|members| members.len() == 2)
    });

    // The connection drops, and the radio says so.
    gone.store(true, Ordering::Relaxed);
    out.join().expect("the bytes went out");
    back.join().expect("the bytes came back");
    told_the_radio(json!({ "event": "closed", "link": 41 }));
    let mut buffer = [0_u8; 53];
    assert_eq!(fetched(41, &mut buffer, 0), -1);
    assert_eq!(arrived(41, b"late"), -1);
    assert_eq!(
        arrived(41, &[]),
        0,
        "nothing arrived, so nothing is refused"
    );
    // SAFETY: a null buffer is allowed, and holds nothing.
    let nothing = unsafe { fissa_link_next(7, std::ptr::null_mut(), 0, 0) };
    assert_eq!(nothing, -1, "no such connection");
}

/// Starts the node through the door and says who this device is.
fn the_node_starts() -> String {
    assert_eq!(answer("view", None)["code"], "not-started");
    let mut buffer = [0_u8; COMMAND_MAX];
    // SAFETY: the buffer is ours and as long as we say.
    let before = unsafe { fissa_radio_next(buffer.as_mut_ptr(), buffer.len(), 0) };
    assert_eq!(before, -1, "there is no node to ask");
    assert_eq!(fetched(1, &mut buffer, 0), -1);
    assert_eq!(arrived(1, b"early"), -1);
    assert_eq!(
        answer("start", Some(json!({ "secret": "nope" })))["code"],
        "bad-request"
    );

    let started = answer("start", Some(json!({ "mdns": false })));
    let me = started["value"]["me"].as_str().expect("a key").to_owned();
    let secret = started["value"]["secret"].as_str().expect("a secret");
    assert_eq!((me.len(), secret.len()), (64, 64));
    let port = started["value"]["port"].as_u64().expect("a port");
    assert!((1..=65_535).contains(&port), "a UDP port: {port}");
    let again = answer("start", None);
    assert_eq!(
        (&again["value"]["me"], &again["value"]["port"]),
        (&json!(me), &json!(port)),
        "a second start says who is already running, and where"
    );

    // As the native module tells the node of a device it found.
    let peer = p2panda_core::SigningKey::generate()
        .verifying_key()
        .to_hex();
    let reached = json!({ "peer": peer, "addresses": ["192.168.1.20:4433", "[fe80::1]:4433"] });
    assert_eq!(answer("know", Some(reached)), json!({ "value": null }));
    let nowhere = json!({ "peer": peer, "addresses": ["nowhere"] });
    assert_eq!(answer("know", Some(nowhere))["code"], "bad-request");
    me
}

/// What is pushed, fetched as a native thread fetches it.
fn pushed(what: &str, wait_ms: u32) -> Option<Value> {
    let what = CString::new(what).expect("no NUL");
    // SAFETY: `what` is a valid C string.
    let raw = unsafe { feed::fissa_next(what.as_ptr(), wait_ms) };
    if raw.is_null() {
        return None;
    }
    // SAFETY: `raw` came from `fissa_next` and is not freed yet.
    let text = unsafe { CStr::from_ptr(raw) }
        .to_str()
        .expect("UTF-8")
        .to_owned();
    // SAFETY: `raw` came from `fissa_next` and is freed once.
    unsafe { fissa_string_free(raw) };
    Some(serde_json::from_str(&text).expect("JSON"))
}

/// In a party with one waiting track.
fn news_through_the_door() {
    while pushed("view", 200).is_some() {}
    let glance = pushed("glance", PATIENCE_MS).expect("the glance as it is");
    assert_eq!(glance["party"]["name"], "Mila's kitchen");
    assert_eq!(glance["party"]["waiting"], 1);
    assert_eq!(glance["party"]["next"]["artists"], json!(["Rick Astley"]));
    assert_eq!(glance["party"]["playing"], Value::Null);
    assert_eq!(glance["party"]["iAmThePlayer"], false);
    assert_eq!(glance["party"]["musicUntilMs"], Value::Null);
    assert_eq!(glance["signIn"], 0);

    answer("setProfile", Some(json!({ "name": "Mila B" })));
    let view = pushed("view", PATIENCE_MS).expect("the new name is news");
    assert_eq!(view["profile"]["name"], "Mila B");
    assert_eq!(
        answer("away", Some(json!({ "away": true })))["value"],
        Value::Null
    );
    answer("away", Some(json!({ "away": false })));
    assert_eq!(answer("keys", None), json!({ "value": null }));
    assert_eq!(answer("renew", None), json!({ "value": "signedOut" }));

    let asked = Instant::now();
    assert_eq!(pushed("nothing we know", 100), None);
    assert!(
        asked.elapsed() >= Duration::from_millis(100),
        "it never spins"
    );
    answer("setProfile", Some(json!({ "name": "Mila" })));
}

/// The node is one per process, so everything that needs it is one test.
#[test]
fn a_party_through_the_door() {
    let me = the_node_starts();

    answer("setProfile", Some(json!({ "name": "Mila" })));
    let invite = answer("host", Some(json!({ "name": "Mila's kitchen" })))["value"]
        .as_str()
        .expect("an invite")
        .to_owned();
    let track = json!({
        "id": "4uLU6hMCjMI75M1A2tKUQC",
        "name": "Never Gonna Give You Up",
        "artists": ["Rick Astley"],
        "image": null,
        "durationMs": 213_573,
    });
    assert_eq!(
        answer("add", Some(json!({ "track": track }))),
        json!({ "value": null })
    );
    let voted = answer(
        "vote",
        Some(json!({ "track": "4uLU6hMCjMI75M1A2tKUQC", "vote": "up" })),
    );
    assert_eq!(voted, json!({ "value": null }));

    let view = &answer("view", None)["value"];
    assert_eq!(view["me"], me);
    assert_eq!(view["invite"], invite);
    assert_eq!(view["queue"][0]["track"]["name"], "Never Gonna Give You Up");
    assert_eq!(
        view["queue"][0]["track"]["explicit"], false,
        "a track the app sent without the flag is not explicit"
    );
    assert_eq!(view["queue"][0]["myVote"], "up");
    assert_eq!(view["queue"][0]["score"], 1);
    assert_eq!(view["queue"][0]["linedUp"], false);
    assert_eq!(answer("version", None)["value"], view["version"]);
    assert_eq!(view["name"], "Mila's kitchen");
    assert_eq!(view["host"]["name"], "Mila");
    assert_eq!(view["isHost"], true);
    assert_eq!(view["members"][0]["isMe"], true);
    assert_eq!(view["rules"]["spotsPerHour"], 5);
    assert_eq!(view["spots"]["used"], 1);

    news_through_the_door();
    the_shop_through_the_door("4uLU6hMCjMI75M1A2tKUQC");

    let rules = json!({
        "name": "Balcony", "spotsPerHour": 3, "skipAt": -2, "duelEvery": null, "explicit": true
    });
    assert_eq!(
        answer("setRules", Some(rules.clone())),
        json!({ "value": null })
    );
    assert_eq!(answer("view", None)["value"]["rules"], rules);
    assert_eq!(
        answer("handOver", Some(json!({ "member": "nobody" })))["code"],
        "not-a-member"
    );
    assert_eq!(answer("devices", None)["code"], "not-signed-in");
    assert_eq!(answer("playOn", None)["code"], "not-signed-in");
    let wind_down = json!({ "how": "windDown", "minutes": 30 });
    assert_eq!(answer("end", Some(wind_down)), json!({ "value": null }));
    let ending = &answer("view", None)["value"]["ending"];
    assert_eq!(ending["how"], "windDown");
    assert!(ending["untilMs"].as_u64().is_some_and(|until| until > 0));
    assert_eq!(
        answer("add", Some(json!({ "track": track })))["code"],
        "closing"
    );
    answer("end", Some(json!({ "how": null })));
    assert_eq!(answer("view", None)["value"]["ending"], Value::Null);
    let taken = answer(
        "takeBack",
        Some(json!({ "track": "4uLU6hMCjMI75M1A2tKUQC" })),
    );
    assert_eq!(taken, json!({ "value": null }));
    assert_eq!(answer("view", None)["value"]["queue"], json!([]));

    // Not signed in, and alone in the party: there is nobody to ask.
    assert_eq!(
        answer("search", Some(json!({ "query": "rick" })))["code"],
        "not-signed-in"
    );
    assert_eq!(answer("skip", None)["code"], "nothing-playing");
    assert_eq!(
        answer("join", Some(json!({ "invite": "hello" })))["code"],
        "bad-invite"
    );
    // A party of an app with another protocol number: the node says who has
    // to update, and the device stays where it is.
    let of = |protocol: u32| json!({ "invite": format!("fissa{protocol}-what-that-app-writes") });
    assert_eq!(
        answer("join", Some(of(fissa_core::PROTOCOL + 1)))["code"],
        "party-is-newer"
    );
    assert_eq!(
        answer("join", Some(of(fissa_core::PROTOCOL - 1)))["code"],
        "party-is-older"
    );
    assert_eq!(answer("view", None)["value"]["invite"], invite);

    the_radio_through_the_door(&invite);

    answer("leave", Some(json!({ "keepTracks": false })));
    assert_eq!(answer("view", None)["value"]["invite"], Value::Null);
    assert_eq!(asked(PATIENCE_MS), Some(json!({ "do": "quiet" })));
}

#[test]
fn an_unknown_operation_is_refused() {
    assert_eq!(answer("dance", None)["code"], "unknown-operation");
}

#[test]
fn a_request_that_is_not_json_is_refused() {
    let refused: Value = serde_json::from_str(&call("join", Some("{"))).expect("JSON");

    assert_eq!(refused["code"], "bad-request");
}

#[test]
fn a_secret_reads_back_as_it_was_written() {
    let secret: [u8; 32] = std::array::from_fn(|at| u8::try_from(at * 7).expect("small"));

    assert_eq!(unhex(&hex(&secret)).ok(), Some(secret));
    assert!(unhex("zz").is_err());
    assert!(unhex(&"é".repeat(32)).is_err());
}

#[test]
fn the_c_functions_carry_a_call_and_its_answer() {
    let op = CString::new("dance").expect("no NUL");

    // SAFETY: `op` is a valid C string and a null request is allowed.
    let raw = unsafe { fissa_call(op.as_ptr(), std::ptr::null()) };
    assert!(!raw.is_null());
    // SAFETY: `raw` came from `fissa_call` and is not freed yet.
    let answer: Value =
        serde_json::from_str(unsafe { CStr::from_ptr(raw) }.to_str().expect("UTF-8"))
            .expect("JSON");
    // SAFETY: `raw` came from `fissa_call` and is freed once.
    unsafe { fissa_string_free(raw) };
    assert_eq!(answer["code"], "unknown-operation");

    // SAFETY: null is allowed for both.
    let raw = unsafe { fissa_call(std::ptr::null(), std::ptr::null()) };
    // SAFETY: `raw` came from `fissa_call` and is not freed yet.
    let answer: Value =
        serde_json::from_str(unsafe { CStr::from_ptr(raw) }.to_str().expect("UTF-8"))
            .expect("JSON");
    // SAFETY: `raw` came from `fissa_call` and is freed once; null is a no-op.
    unsafe {
        fissa_string_free(raw);
        fissa_string_free(std::ptr::null_mut());
    }
    assert_eq!(answer["code"], "no-operation");
    assert_eq!(fissa_abi_version(), ABI_VERSION);
}

/// iOS only lets an app browse for Bonjour services it names in its
/// Info.plist. p2panda derives the service name from the network id, so a
/// new network id needs a new name in app.json.
#[test]
fn app_json_names_the_bonjour_service_of_this_network() {
    let network_id = Settings::for_the_app(None).network_id;
    let digest = p2panda_core::Hash::digest(network_id).to_hex();
    let service = format!("_p2pandav1{}._udp", &digest[..32]);

    let app_json = include_str!("../../../apps/native/app.json");

    assert!(
        app_json.contains(&service),
        "app.json should name {service}"
    );
}
