use super::*;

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

/// Starts the node through the door and says who this device is.
fn the_node_starts() -> String {
    assert_eq!(answer("view", None)["code"], "not-started");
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
    answer("leave", Some(json!({ "keepTracks": false })));
    assert_eq!(answer("view", None)["value"]["invite"], Value::Null);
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
