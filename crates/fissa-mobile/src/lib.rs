//! The app's door into the node.
//!
//! What the app does goes through three C functions: [`fissa_call`] takes
//! the name of an operation and a JSON request and gives back a JSON
//! answer, [`fissa_string_free`] gives that answer back, and
//! [`fissa_abi_version`] lets the app refuse a library it was not built
//! for. Android reaches the same [`call`] through JNI (see `android.rs`).
//!
//! Only strings cross there: no handles and no callbacks. The app learns
//! about changes from [`feed::fissa_next`], a call that sleeps until there
//! is something new. A native thread sits in it and passes the answer on to
//! JavaScript as an event, so nothing asks on a timer.
//!
//! The phone's radio has three functions more, in [`radio`]. They carry
//! bytes, which a string cannot, and they too are only ever called by the
//! native side.

use std::ffi::{c_char, CStr, CString};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::panic::catch_unwind;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use fissa_core::{Ending, TrackId, Vote};
use fissa_node::app::{App, AppError, Buy, Invite, Keys, RadioEvent, RulesView, Settings};
use fissa_node::spotify::Track;
use p2panda_core::VerifyingKey;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[cfg(target_os = "android")]
pub mod android;
pub mod feed;
pub mod radio;

/// Goes up when an operation or a field is renamed, removed or changes
/// meaning. New operations and new optional fields leave it alone.
pub const ABI_VERSION: u32 = 2;

/// The one node of this process.
static APP: Mutex<Option<Arc<App>>> = Mutex::new(None);

/// Wakes who waits for the node to start.
static STARTED: Condvar = Condvar::new();

/// Why a call was refused: a stable code for the app, a message for people.
struct Fault {
    code: &'static str,
    message: String,
}

impl Fault {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<AppError> for Fault {
    fn from(error: AppError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

/// A track as the app sends and receives it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    id: String,
    name: String,
    artists: Vec<String>,
    image: Option<String>,
    duration_ms: u32,
    #[serde(default)]
    explicit: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    /// The device's identity from an earlier start, as hex.
    secret: Option<String>,
    /// Look for other devices on the local network. On by default.
    mdns: Option<bool>,
    /// A folder of the app's own, where the party is kept across restarts.
    data_dir: Option<String>,
}

#[derive(Deserialize)]
struct Join {
    invite: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignIn {
    access_token: String,
    /// With these the node keeps the sign-in good by itself.
    #[serde(flatten)]
    renewal: Option<Renewal>,
    device: Option<String>,
    /// Whether this device may become the player. Absent: as it was.
    play: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Renewal {
    client_id: String,
    refresh_token: String,
    /// When the access token expires, in milliseconds since 1970.
    expires_at_ms: u64,
}

/// Whether the system may stop the app soon.
#[derive(Deserialize)]
struct Away {
    away: bool,
}

#[derive(Deserialize)]
struct Search {
    query: String,
}

#[derive(Deserialize)]
struct Add {
    track: Found,
}

#[derive(Deserialize)]
struct Cast {
    track: String,
    vote: Vote,
}

#[derive(Deserialize)]
struct Host {
    /// What to call the party.
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Leave {
    /// Whether this member's tracks stay in the queue. Absent: they stay.
    keep_tracks: Option<bool>,
}

#[derive(Deserialize)]
struct SetProfile {
    name: String,
    image: Option<String>,
}

#[derive(Deserialize)]
struct PlayOn {
    /// A Spotify device id. Absent: whichever speaker Spotify has active.
    device: Option<String>,
}

#[derive(Deserialize)]
struct OfPlaylist {
    playlist: String,
}

#[derive(Deserialize)]
struct OfTrack {
    track: String,
}

#[derive(Deserialize)]
struct OfMember {
    member: String,
}

#[derive(Deserialize)]
struct Spend {
    what: Buy,
    /// The waiting track it is for. An extra spot needs none.
    track: Option<String>,
}

#[derive(Deserialize)]
struct DuelVote {
    /// The id of the open duel, from the view.
    duel: String,
    /// The id of one of its two tracks.
    pick: String,
}

/// How to end the party. Absent `how` calls the ending off.
#[derive(Deserialize)]
struct End {
    how: Option<HowToEnd>,
    /// For a wind-down: how long the queue may still play.
    minutes: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum HowToEnd {
    LastTrack,
    WindDown,
    Now,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Speaker {
    id: Option<String>,
    name: String,
    is_active: bool,
    kind: String,
}

#[derive(Deserialize)]
struct Know {
    peer: String,
    addresses: Vec<SocketAddr>,
}

/// Runs one operation and gives the answer as JSON: `{"value": …}`, or
/// `{"error": …, "code": …}` when it was refused.
#[must_use]
pub fn call(op: &str, request: Option<&str>) -> String {
    let answer = catch_unwind(|| run(op, request))
        .unwrap_or_else(|_| Err(Fault::new("crashed", format!("{op} crashed"))));
    match answer {
        Ok(value) => json!({ "value": value }),
        Err(fault) => json!({ "error": fault.message, "code": fault.code }),
    }
    .to_string()
}

fn run(op: &str, request: Option<&str>) -> Result<Value, Fault> {
    if let Some(answer) = asked(op, request)? {
        return Ok(answer);
    }
    // The other operations answer nothing: the app reads the new view.
    told(op, request).map(|()| Value::Null)
}

/// The operations that answer something. `None` for any other operation.
fn asked(op: &str, request: Option<&str>) -> Result<Option<Value>, Fault> {
    let answer = match op {
        "start" => start(&read(request)?),
        "version" => done(app()?.version()),
        "view" => done(app()?.view()),
        "glance" => done(app()?.glance()),
        "keys" => done(app()?.keys()),
        "renew" => done(app()?.renew()),
        "host" => {
            let host: Host = read(request)?;
            done(app()?.host(host.name.as_deref())?.to_string())
        }
        "account" => {
            let account = app()?.account()?;
            done(json!({
                "name": account.name,
                "image": account.image,
                "premium": account.premium,
            }))
        }
        "devices" => {
            let devices = app()?.devices()?;
            let speakers: Vec<Speaker> = devices
                .into_iter()
                .map(|device| Speaker {
                    id: device.id,
                    name: device.name,
                    is_active: device.is_active,
                    kind: device.kind,
                })
                .collect();
            done(speakers)
        }
        "suggestions" => {
            let found = app()?.suggestions()?;
            done(found.into_iter().map(Found::from).collect::<Vec<_>>())
        }
        "playlists" => {
            let playlists = app()?.playlists()?;
            let shown: Vec<Value> = playlists
                .into_iter()
                .map(|playlist| {
                    json!({
                        "id": playlist.id,
                        "name": playlist.name,
                        "image": playlist.image,
                        "tracks": playlist.tracks,
                    })
                })
                .collect();
            done(shown)
        }
        "addPlaylist" => {
            let of: OfPlaylist = read(request)?;
            done(app()?.add_playlist(&of.playlist)?)
        }
        "search" => {
            let search: Search = read(request)?;
            let found = app()?.search(&search.query)?;
            done(found.into_iter().map(Found::from).collect::<Vec<_>>())
        }
        _ => return Ok(None),
    };
    answer.map(Some)
}

/// The operations that only do something.
fn told(op: &str, request: Option<&str>) -> Result<(), Fault> {
    match op {
        "join" => {
            let join: Join = read(request)?;
            app()?.join(&join.invite.parse::<Invite>()?)?;
        }
        "leave" => {
            let leave: Leave = read(request)?;
            app()?.leave(leave.keep_tracks.unwrap_or(true));
        }
        "setProfile" => {
            let profile: SetProfile = read(request)?;
            app()?.set_profile(&profile.name, profile.image)?;
        }
        "signOut" => app()?.sign_out(),
        "away" => {
            let away: Away = read(request)?;
            app()?.set_away(away.away);
        }
        "playOn" => {
            let on: PlayOn = read(request)?;
            app()?.play_on(on.device)?;
        }
        "takeBack" => {
            let of: OfTrack = read(request)?;
            app()?.take_back(&of.track)?;
        }
        "setRules" => {
            let rules: RulesView = read(request)?;
            app()?.set_rules(rules.into())?;
        }
        "handOver" => {
            let of: OfMember = read(request)?;
            app()?.hand_over(&of.member)?;
        }
        "remove" => {
            let of: OfMember = read(request)?;
            app()?.remove(&of.member)?;
        }
        "end" => {
            let end: End = read(request)?;
            app()?.end(end.how.map(|how| ending(&how, end.minutes)))?;
        }
        "signIn" => {
            let sign_in: SignIn = read(request)?;
            let app = app()?;
            match sign_in.renewal {
                Some(renewal) => app.stay_signed_in(
                    Keys {
                        client_id: renewal.client_id,
                        access_token: sign_in.access_token,
                        refresh_token: renewal.refresh_token,
                        expires_at_ms: renewal.expires_at_ms,
                    },
                    sign_in.device,
                    sign_in.play,
                ),
                None => app.sign_in(&sign_in.access_token, sign_in.device, sign_in.play),
            }
        }
        "add" => {
            let add: Add = read(request)?;
            app()?.add(add.track.into())?;
        }
        "vote" => {
            let cast: Cast = read(request)?;
            app()?.vote(&cast.track, cast.vote)?;
        }
        "skip" => app()?.skip()?,
        "spend" => {
            let spend: Spend = read(request)?;
            app()?.spend(spend.what, spend.track.as_deref())?;
        }
        "duelVote" => {
            let vote: DuelVote = read(request)?;
            app()?.duel_vote(&vote.duel, &vote.pick)?;
        }
        "radio" => {
            let event: RadioEvent = read(request)?;
            app()?.radio(event);
        }
        "know" => {
            let know: Know = read(request)?;
            let peer: VerifyingKey = know
                .peer
                .parse()
                .map_err(|_| Fault::new("bad-request", "that is not a member's key"))?;
            app()?.know(peer, know.addresses)?;
        }
        _ => {
            return Err(Fault::new(
                "unknown-operation",
                format!("unknown operation: {op}"),
            ))
        }
    }
    Ok(())
}

/// A wind-down ends this many minutes from now when the app names none.
const WIND_DOWN_MINUTES: u64 = 30;

fn ending(how: &HowToEnd, minutes: Option<u64>) -> Ending {
    match how {
        HowToEnd::LastTrack => Ending::LastTrack,
        HowToEnd::Now => Ending::Now,
        HowToEnd::WindDown => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            let left = minutes.unwrap_or(WIND_DOWN_MINUTES).saturating_mul(60);
            let until = now.as_micros() + u128::from(left) * 1_000_000;
            Ending::WindDown {
                until: u64::try_from(until).unwrap_or(u64::MAX),
            }
        }
    }
}

fn read<T: DeserializeOwned>(request: Option<&str>) -> Result<T, Fault> {
    serde_json::from_str(request.unwrap_or("{}"))
        .map_err(|error| Fault::new("bad-request", error.to_string()))
}

fn done<T: Serialize>(value: T) -> Result<Value, Fault> {
    serde_json::to_value(value).map_err(|error| Fault::new("bad-answer", error.to_string()))
}

fn app() -> Result<Arc<App>, Fault> {
    APP.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .ok_or_else(|| Fault::new("not-started", "call start first"))
}

/// The node, once it runs. `None` when it did not start within `wait`.
fn app_within(wait: Duration) -> Option<Arc<App>> {
    let running = APP.lock().unwrap_or_else(PoisonError::into_inner);
    let (running, _) = STARTED
        .wait_timeout_while(running, wait, |running| running.is_none())
        .unwrap_or_else(PoisonError::into_inner);
    running.clone()
}

/// Starts the node, or says who this device is when it already runs. The
/// app keeps the returned secret in secure storage and passes it back on
/// the next launch, so the device stays the same member.
///
/// `port` is the UDP port the node listens on over IPv4, for the app to
/// announce with the phone's own Bonjour or NSD.
fn start(request: &Start) -> Result<Value, Fault> {
    let mut running = APP.lock().unwrap_or_else(PoisonError::into_inner);
    let app = if let Some(app) = running.as_ref() {
        Arc::clone(app)
    } else {
        let secret = request.secret.as_deref().map(unhex).transpose()?;
        let mut settings = Settings::for_the_app(secret);
        settings.mdns = request.mdns.unwrap_or(true);
        settings.data = request.data_dir.as_deref().map(Into::into);
        let app = Arc::new(App::start(settings)?);
        *running = Some(Arc::clone(&app));
        STARTED.notify_all();
        app
    };
    drop(running);
    Ok(json!({ "me": app.me().to_hex(), "secret": hex(&app.secret()), "port": app.port() }))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn unhex(text: &str) -> Result<[u8; 32], Fault> {
    let bad = || Fault::new("bad-request", "the secret is not 32 bytes of hex");
    let mut bytes = [0; 32];
    if text.len() != 64 || !text.is_ascii() {
        return Err(bad());
    }
    for (byte, pair) in bytes.iter_mut().zip(text.as_bytes().chunks(2)) {
        let pair = std::str::from_utf8(pair).map_err(|_| bad())?;
        *byte = u8::from_str_radix(pair, 16).map_err(|_| bad())?;
    }
    Ok(bytes)
}

impl From<Track> for Found {
    fn from(track: Track) -> Self {
        Self {
            id: track.id.0,
            name: track.name,
            artists: track.artists,
            image: track.images.into_iter().next(),
            duration_ms: track.duration_ms,
            explicit: track.explicit,
        }
    }
}

impl From<Found> for Track {
    fn from(found: Found) -> Self {
        Self {
            id: TrackId(found.id),
            name: found.name,
            artists: found.artists,
            duration_ms: found.duration_ms,
            images: found.image.into_iter().collect(),
            explicit: found.explicit,
        }
    }
}

/// Runs one operation. Returns a JSON answer that the caller gives back with
/// [`fissa_string_free`], or null when memory ran out.
///
/// # Safety
///
/// `op` and `request` are each null or a pointer to a NUL-terminated string
/// that stays valid for the call.
#[no_mangle]
pub unsafe extern "C" fn fissa_call(op: *const c_char, request: *const c_char) -> *mut c_char {
    // SAFETY: the caller promises both are null or valid C strings.
    let (op, request) = unsafe { (text(op), text(request)) };
    let answer = match (op, request) {
        (Ok(Some(op)), Ok(request)) => call(op, request),
        (Ok(None), _) => refused("no-operation", "the call names no operation"),
        (Err(()), _) | (_, Err(())) => refused("bad-request", "the call is not UTF-8"),
    };
    CString::new(answer).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// Gives back a string that [`fissa_call`] returned.
///
/// # Safety
///
/// `answer` is null or a pointer from [`fissa_call`] that was not freed yet.
#[no_mangle]
pub unsafe extern "C" fn fissa_string_free(answer: *mut c_char) {
    if !answer.is_null() {
        // SAFETY: the caller promises it came from `CString::into_raw`.
        drop(unsafe { CString::from_raw(answer) });
    }
}

#[no_mangle]
pub extern "C" fn fissa_abi_version() -> u32 {
    ABI_VERSION
}

fn refused(code: &str, message: &str) -> String {
    json!({ "error": message, "code": code }).to_string()
}

/// # Safety
///
/// `pointer` is null or a valid NUL-terminated string that outlives `'a`.
unsafe fn text<'a>(pointer: *const c_char) -> Result<Option<&'a str>, ()> {
    if pointer.is_null() {
        return Ok(None);
    }
    // SAFETY: not null, and the caller promises a valid C string.
    let text = unsafe { CStr::from_ptr(pointer) };
    text.to_str().map(Some).map_err(|_| ())
}

#[cfg(test)]
mod tests;
