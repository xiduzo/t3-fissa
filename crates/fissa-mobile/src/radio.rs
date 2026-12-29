//! The radio's side of the door: the one place where bytes cross it.
//!
//! A phone's Bluetooth is driven by the app's native code, and the node
//! decides what it does (see `fissa_node::app::RadioEvent`). What the radio
//! reports goes through [`crate::fissa_call`] as the operation `radio`,
//! like everything else. Three more functions carry what a call cannot:
//!
//! - [`fissa_link_received`] hands the node the bytes that arrived on a
//!   connection,
//! - [`fissa_link_next`] fetches the bytes the node has for a connection,
//! - [`fissa_radio_next`] fetches the next thing the node asks of the
//!   radio, as JSON.
//!
//! The node still calls nothing: the native side asks, and waits a while
//! for an answer. It asks from threads of its own, one for the commands
//! and one for each connection. The caller owns every buffer, so nothing
//! is given back.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use fissa_node::app::Pulled;

/// The link is over, or the node has not started: close the connection.
pub const OVER: isize = -1;

/// The buffer is too small for the next command. The command waits: ask
/// again with a buffer of [`COMMAND_MAX`] bytes.
pub const TOO_SMALL: isize = -2;

/// No command is longer than this.
pub const COMMAND_MAX: usize = 1024;

/// The most bytes one call hands over or fetches. A radio moves far less
/// at a time.
const MOST: usize = 64 * 1024;

/// A command that was fetched from the node and did not fit the buffer the
/// native side brought.
static KEPT: Mutex<Option<String>> = Mutex::new(None);

/// Hands the node bytes that arrived on a connection. `false` when the
/// link is over.
pub(crate) fn received(link: u64, bytes: &[u8]) -> bool {
    let taken = catch_unwind(|| match crate::app() {
        Ok(app) => app.link_received(link, bytes),
        Err(_) => false,
    });
    taken.unwrap_or(false)
}

/// Fetches the bytes the node has for a connection. Returns how many were
/// written, 0 when there are none yet, or [`OVER`].
pub(crate) fn next(link: u64, into: &mut [u8], wait: Duration) -> isize {
    let pulled = catch_unwind(AssertUnwindSafe(|| match crate::app() {
        Ok(app) => app.link_next(link, into, wait),
        Err(_) => Pulled::Over,
    }));
    match pulled {
        Ok(Pulled::Bytes(count)) => isize::try_from(count).unwrap_or(OVER),
        Ok(Pulled::Nothing) => 0,
        Ok(Pulled::Over) | Err(_) => OVER,
    }
}

/// The next thing the node asks of the radio, as JSON. `Err` when the node
/// has not started.
pub(crate) fn next_command(wait: Duration) -> Result<Option<String>, ()> {
    let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner).take();
    if kept.is_some() {
        return Ok(kept);
    }
    let asked = catch_unwind(|| {
        let app = crate::app().map_err(|_| ())?;
        let command = app.radio_next(wait);
        Ok(command.and_then(|command| serde_json::to_string(&command).ok()))
    });
    asked.unwrap_or(Err(()))
}

fn keep(command: String) {
    *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = Some(command);
}

fn wait(timeout_ms: u32) -> Duration {
    Duration::from_millis(u64::from(timeout_ms))
}

/// Hands the node bytes that arrived on a connection. `link` is the number
/// the native side gave the connection when it reported it open.
///
/// It returns when the node took the bytes, which is at once unless the
/// node is behind. Then the caller stops reading, and the other phone
/// stops sending.
///
/// Returns 0, or -1 when the link is over: close the connection.
///
/// # Safety
///
/// `bytes` is null or points to `len` bytes that stay valid for the call.
#[no_mangle]
pub unsafe extern "C" fn fissa_link_received(link: u64, bytes: *const u8, len: usize) -> i32 {
    if bytes.is_null() || len == 0 {
        return 0;
    }
    // SAFETY: not null, and the caller promises `len` readable bytes.
    let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
    // In pieces, so that no call makes the node hold more than a little.
    for piece in bytes.chunks(MOST) {
        if !received(link, piece) {
            return -1;
        }
    }
    0
}

/// Writes the next bytes the node has for a connection into `into`, and
/// waits up to `timeout_ms` for some. What does not fit comes with the
/// next call. One thread at a time for each link.
///
/// Returns how many bytes were written, 0 when there are none yet, or -1
/// when the link is over: close the connection.
///
/// # Safety
///
/// `into` is null or points to `cap` bytes the caller may write to, and
/// that stay valid for the call.
#[no_mangle]
pub unsafe extern "C" fn fissa_link_next(
    link: u64,
    into: *mut u8,
    cap: usize,
    timeout_ms: u32,
) -> isize {
    // The bytes are fetched into memory of our own first: what the caller
    // brought may never have been written to, and Rust may not look at it.
    let mut fetched = vec![0; if into.is_null() { 0 } else { cap.min(MOST) }];
    let count = next(link, &mut fetched, wait(timeout_ms));
    if let Ok(count @ 1..) = usize::try_from(count) {
        // SAFETY: `into` is not null, the caller promises `cap` writable
        // bytes, and `count` is at most `cap`. The two do not overlap:
        // `fetched` is ours.
        unsafe { std::ptr::copy_nonoverlapping(fetched.as_ptr(), into, count) };
    }
    count
}

/// Writes the next thing the node asks of the radio into `into`, as JSON
/// in UTF-8 with no NUL at the end, and waits up to `timeout_ms` for one.
///
/// Returns how many bytes were written, 0 when nothing is asked, -1 when
/// the node has not started, or -2 when `cap` is too small: the command
/// waits for a call with [`COMMAND_MAX`] bytes.
///
/// # Safety
///
/// `into` is null or points to `cap` bytes the caller may write to, and
/// that stay valid for the call.
#[no_mangle]
pub unsafe extern "C" fn fissa_radio_next(into: *mut u8, cap: usize, timeout_ms: u32) -> isize {
    let command = match next_command(wait(timeout_ms)) {
        Ok(Some(command)) => command,
        Ok(None) => return 0,
        Err(()) => return OVER,
    };
    let Ok(count) = isize::try_from(command.len()) else {
        return TOO_SMALL;
    };
    if into.is_null() || command.len() > cap {
        keep(command);
        return TOO_SMALL;
    }
    // SAFETY: `into` is not null, the caller promises `cap` writable bytes,
    // and the command is no longer than that. The two do not overlap: the
    // command is ours.
    unsafe { std::ptr::copy_nonoverlapping(command.as_ptr(), into, command.len()) };
    count
}
