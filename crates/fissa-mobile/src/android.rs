//! The same door for Android: JNI functions for
//! `com.fissa.node.FissaNodeModule`. Renaming that package, class or its
//! native methods breaks the link, and only at the first call.

use jni::objects::{JObject, JString};
use jni::sys::{jint, jstring};
use jni::JNIEnv;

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
    match env.new_string(answer) {
        Ok(answer) => answer.into_raw(),
        // A bare null would crash the JVM later, far from the cause.
        Err(_) => {
            let _ = env.throw_new("java/lang/IllegalStateException", "fissa ran out of memory");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_fissa_node_FissaNodeModule_nativeAbiVersion<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jint {
    jint::try_from(crate::ABI_VERSION).unwrap_or(jint::MAX)
}

fn text(env: &mut JNIEnv<'_>, text: &JString<'_>) -> Option<String> {
    if text.is_null() {
        return None;
    }
    env.get_string(text).ok().map(Into::into)
}
