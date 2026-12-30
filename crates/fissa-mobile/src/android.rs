//! The same door for Android: JNI functions for
//! `com.fissa.node.FissaNodeModule`. Renaming that package, class or its
//! native methods breaks the link, and only at the first call.

use std::time::Duration;

use jni::objects::{JByteArray, JObject, JString};
use jni::sys::{jbyte, jint, jlong, jsize, jstring};
use jni::JNIEnv;

use crate::{feed, radio};

#[no_mangle]
pub extern "system" fn Java_com_fissa_node_FissaNodeModule_nativeCall<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    op: JString<'local>,
    request: JString<'local>,
) -> jstring {
    let answer = match text(&mut env, &op) {
        Some(op) => {
            let request = text(&mut env, &request);
            crate::call(&op, request.as_deref())
        }
        None => crate::refused("no-operation", "the call names no operation"),
    };
    let Ok(answer) = env.new_string(answer) else {
        // A bare null would crash the JVM later, far from the cause.
        let _ = env.throw_new("java/lang/IllegalStateException", "fissa ran out of memory");
        return std::ptr::null_mut();
    };
    answer.into_raw()
}

#[no_mangle]
pub extern "system" fn Java_com_fissa_node_FissaNodeModule_nativeAbiVersion<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jint {
    jint::try_from(crate::ABI_VERSION).unwrap_or(jint::MAX)
}

/// The number of a connection, as Kotlin holds it in a `Long`.
fn link(link: jlong) -> u64 {
    u64::from_ne_bytes(link.to_ne_bytes())
}

fn wait(timeout_ms: jint) -> Duration {
    Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0))
}

/// Hands the node the first `length` bytes of `bytes`, which arrived on a
/// connection. Returns 0, or -1 when the link is over: close the
/// connection. See [`radio::fissa_link_received`].
#[no_mangle]
pub extern "system" fn Java_com_fissa_node_FissaNodeModule_nativeLinkReceived<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
    connection: jlong,
    bytes: JByteArray<'local>,
    length: jint,
) -> jint {
    let held = env.get_array_length(&bytes).unwrap_or(0);
    let length = usize::try_from(length.min(held)).unwrap_or(0);
    let mut arrived: Vec<jbyte> = vec![0; length];
    if length == 0 || env.get_byte_array_region(&bytes, 0, &mut arrived).is_err() {
        return 0;
    }
    let arrived: Vec<u8> = arrived
        .into_iter()
        .map(|byte| u8::from_ne_bytes(byte.to_ne_bytes()))
        .collect();
    if radio::received(link(connection), &arrived) {
        0
    } else {
        -1
    }
}

/// Writes the next bytes the node has for a connection into `into`, and
/// waits up to `timeout_ms` for some. Returns how many were written, 0 when
/// there are none yet, or -1 when the link is over: close the connection.
/// See [`radio::fissa_link_next`].
#[no_mangle]
pub extern "system" fn Java_com_fissa_node_FissaNodeModule_nativeLinkNext<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
    connection: jlong,
    into: JByteArray<'local>,
    timeout_ms: jint,
) -> jint {
    let room = env.get_array_length(&into).unwrap_or(0);
    let mut fetched = vec![0; usize::try_from(room).unwrap_or(0)];
    let count = radio::next(link(connection), &mut fetched, wait(timeout_ms));
    let Ok(written @ 1..) = usize::try_from(count) else {
        return if count == 0 { 0 } else { -1 };
    };
    let fetched: Vec<jbyte> = fetched[..written]
        .iter()
        .map(|byte| jbyte::from_ne_bytes(byte.to_ne_bytes()))
        .collect();
    if env.set_byte_array_region(&into, 0, &fetched).is_err() {
        return -1;
    }
    jsize::try_from(written).unwrap_or(-1)
}

/// The next thing the node asks of the radio, as JSON, after waiting up to
/// `timeout_ms` for one. Null when nothing is asked, or the node has not
/// started. See [`radio::fissa_radio_next`].
#[no_mangle]
pub extern "system" fn Java_com_fissa_node_FissaNodeModule_nativeRadioNext<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
    timeout_ms: jint,
) -> jstring {
    let Ok(Some(command)) = radio::next_command(wait(timeout_ms)) else {
        return std::ptr::null_mut();
    };
    // Null here reads as "nothing is asked": the command is lost, and the
    // node asks again when it matters.
    env.new_string(command)
        .map_or(std::ptr::null_mut(), JString::into_raw)
}

/// What is newer than this door last gave out, as JSON, after waiting up to
/// `timeout_ms` for it. Null when there is nothing. See
/// [`feed::fissa_next`].
#[no_mangle]
pub extern "system" fn Java_com_fissa_node_FissaNodeModule_nativeNext<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    what: JString<'local>,
    timeout_ms: jint,
) -> jstring {
    let what = text(&mut env, &what).unwrap_or_default();
    let Some(news) = feed::next(&what, wait(timeout_ms)) else {
        return std::ptr::null_mut();
    };
    // Null reads as "nothing new". The next change says all of it again.
    env.new_string(news)
        .map_or(std::ptr::null_mut(), JString::into_raw)
}

fn text(env: &mut JNIEnv<'_>, text: &JString<'_>) -> Option<String> {
    if text.is_null() {
        return None;
    }
    env.get_string(text).ok().map(Into::into)
}
