//! What the node pushes out through the door.
//!
//! [`fissa_next`] sleeps until there is something newer than it last gave
//! out. A native thread sits in it, one for each kind of news, and hands
//! what comes to JavaScript as an event. To JavaScript that is a push. To
//! this side it is a call like the others: no function pointer to keep
//! alive, and no Rust thread that enters the Java machine (ADR-0013).

use std::ffi::{c_char, CString};
use std::panic::catch_unwind;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use fissa_node::app::{Glance, Seen};

/// What the thread that reads the view was given last.
static VIEW: Mutex<Option<Seen<()>>> = Mutex::new(None);
static GLANCE: Mutex<Option<Seen<Glance>>> = Mutex::new(None);

/// The next `view` or `glance` as JSON, once there is one that is newer than
/// what this gave out last. `None` when there is none within `wait`. It
/// waits as long when the node has not started, so a loop around it never
/// spins.
pub(crate) fn next(what: &str, wait: Duration) -> Option<String> {
    let until = Instant::now() + wait;
    let left = || until.saturating_duration_since(Instant::now());
    let news = catch_unwind(|| {
        let app = crate::app_within(wait)?;
        match what {
            "view" => {
                let mut seen = VIEW.lock().unwrap_or_else(PoisonError::into_inner);
                let view = app.next_view(seen.get_or_insert_with(Seen::default), left())?;
                serde_json::to_string(&view).ok()
            }
            "glance" => {
                let mut seen = GLANCE.lock().unwrap_or_else(PoisonError::into_inner);
                let glance = app.next_glance(seen.get_or_insert_with(Seen::default), left())?;
                serde_json::to_string(&glance).ok()
            }
            _ => None,
        }
    });
    let news = news.ok().flatten();
    if news.is_none() {
        std::thread::sleep(left());
    }
    news
}

/// Sleeps until there is something newer than this last gave out, and gives
/// it as JSON. `what` is `view`, everything a screen shows, or `glance`, the
/// party in one line for outside the app. Null when there is nothing within
/// `wait_ms`. The caller gives the string back with
/// [`crate::fissa_string_free`]. One thread for each `what`.
///
/// # Safety
///
/// `what` is null or a pointer to a NUL-terminated string that stays valid
/// for the call.
#[no_mangle]
pub unsafe extern "C" fn fissa_next(what: *const c_char, wait_ms: u32) -> *mut c_char {
    // SAFETY: the caller promises null or a valid C string.
    let what = unsafe { crate::text(what) };
    let what = what.ok().flatten().unwrap_or_default();
    next(what, Duration::from_millis(wait_ms.into()))
        .and_then(|news| CString::new(news).ok())
        .map_or(std::ptr::null_mut(), CString::into_raw)
}
