//! The app's door into the node.
//!
//! The whole surface is three C functions: [`fissa_call`] takes the name of
//! an operation and a JSON request and gives back a JSON answer,
//! [`fissa_string_free`] gives that answer back, and [`fissa_abi_version`]
//! lets the app refuse a library it was not built for. Android reaches the
//! same [`call`] through JNI (see `android.rs`).
//!
//! Only strings cross the boundary: no handles and no callbacks. The app
//! learns about changes by asking for `version` and fetching a new `view`
//! when the number has moved.

use std::ffi::{c_char, CStr, CString};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::panic::catch_unwind;
use std::sync::{Arc, Mutex, PoisonError};

use fissa_core::{TrackId, Vote};
use fissa_node::app::{App, AppError, Invite, Settings};
use fissa_node::spotify::Track;
use p2panda_core::{Hash, VerifyingKey};
use p2panda_net::iroh_endpoint::IrohConfig;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[cfg(target_os = "android")]
pub mod android;

/// Goes up when an operation or a field is renamed, removed or changes
/// meaning. New operations and new optional fields leave it alone.
pub const ABI_VERSION: u32 = 1;

/// Devices only talk to devices with the same network id.
const NETWORK: &[u8] = b"fissa/1";

/// The one node of this process.
static APP: Mutex<Option<Arc<App>>> = Mutex::new(None);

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
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    /// The device's identity from an earlier start, as hex.
    secret: Option<String>,
    /// Look for other devices on the local network. On by default.
    mdns: Option<bool>,
}

#[derive(Deserialize)]
struct Join {
    invite: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignIn {
    access_token: String,
    device: Option<String>,
    /// Whether this device may become the player. Absent: as it was.
    play: Option<bool>,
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
    match op {
        "start" => return start(&read(request)?),
        "version" => return done(app()?.version()),
        "view" => return done(app()?.view()),
        "host" => return done(app()?.host()?.to_string()),
        "search" => {
            let search: Search = read(request)?;
            let found = app()?.search(&search.query)?;
            return done(found.into_iter().map(Found::from).collect::<Vec<_>>());
        }
        "join" => {
            let join: Join = read(request)?;
            app()?.join(&join.invite.parse::<Invite>()?)?;
        }
        "leave" => app()?.leave(),
        "signIn" => {
            let sign_in: SignIn = read(request)?;
            app()?.sign_in(&sign_in.access_token, sign_in.device, sign_in.play);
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
    // These operations answer nothing: the app reads the new view.
    Ok(Value::Null)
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

/// Starts the node, or says who this device is when it already runs. The
/// app keeps the returned secret in secure storage and passes it back on
/// the next launch, so the device stays the same member.
fn start(request: &Start) -> Result<Value, Fault> {
    let mut running = APP.lock().unwrap_or_else(PoisonError::into_inner);
    let app = if let Some(app) = running.as_ref() {
        Arc::clone(app)
    } else {
        let secret = request.secret.as_deref().map(unhex).transpose()?;
        let app = Arc::new(App::start(Settings {
            secret,
            network_id: *Hash::digest(NETWORK).as_bytes(),
            bind: IrohConfig::default(),
            mdns: request.mdns.unwrap_or(true),
        })?);
        *running = Some(Arc::clone(&app));
        app
    };
    drop(running);
    Ok(json!({ "me": app.me().to_hex(), "secret": hex(&app.secret()) }))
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
