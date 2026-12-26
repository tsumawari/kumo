//! Thin Android JNI bindings exposing `crate::bridge` to `dev.kumo.mobile.core.KumoCoreNative`.

use crate::bridge;
use crate::ws::{WsHandle, spawn_ws_stream};
use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::sys::jstring;
use std::sync::{Mutex, OnceLock};

static EVENTS_WS: OnceLock<Mutex<Option<WsHandle>>> = OnceLock::new();

fn jstr(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s)
        .map(|js| js.into())
        .unwrap_or_default()
}

fn to_jstring(env: &mut JNIEnv, s: String) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeInitLogger(
    _env: JNIEnv,
    _class: JClass,
) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("KumoCore"),
    );
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeCheckHealth(
    mut env: JNIEnv,
    _class: JClass,
    backend_url: JString,
) -> jstring {
    let url = jstr(&mut env, &backend_url);
    to_jstring(&mut env, bridge::check_health_json(&url))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeLoadWorkspace(
    mut env: JNIEnv,
    _class: JClass,
    backend_url: JString,
) -> jstring {
    let url = jstr(&mut env, &backend_url);
    to_jstring(&mut env, bridge::load_workspace_json(&url))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeProjectSchedule(
    mut env: JNIEnv,
    _class: JClass,
    req_json: JString,
) -> jstring {
    let req = jstr(&mut env, &req_json);
    to_jstring(&mut env, bridge::project_schedule_json(&req))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeAcceptProposal(
    mut env: JNIEnv,
    _class: JClass,
    req_json: JString,
) -> jstring {
    let req = jstr(&mut env, &req_json);
    to_jstring(&mut env, bridge::accept_proposal_json(&req))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeUpdateWeights(
    mut env: JNIEnv,
    _class: JClass,
    req_json: JString,
) -> jstring {
    let req = jstr(&mut env, &req_json);
    to_jstring(&mut env, bridge::update_weights_json(&req))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeResetWeights(
    mut env: JNIEnv,
    _class: JClass,
    req_json: JString,
) -> jstring {
    let req = jstr(&mut env, &req_json);
    to_jstring(&mut env, bridge::reset_weights_json(&req))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeSaveProfileSettings(
    mut env: JNIEnv,
    _class: JClass,
    req_json: JString,
) -> jstring {
    let req = jstr(&mut env, &req_json);
    to_jstring(&mut env, bridge::save_profile_settings_json(&req))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeExtractPdfBytes(
    mut env: JNIEnv,
    _class: JClass,
    file_name: JString,
    bytes: JByteArray,
) -> jstring {
    let name = jstr(&mut env, &file_name);
    let raw = env.convert_byte_array(bytes).unwrap_or_default();
    to_jstring(&mut env, bridge::extract_pdf_bytes_json(&name, &raw))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeBuildSystemPrompt(
    mut env: JNIEnv,
    _class: JClass,
    req_json: JString,
) -> jstring {
    let req = jstr(&mut env, &req_json);
    to_jstring(&mut env, bridge::build_system_prompt_json(&req))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeExecuteTool(
    mut env: JNIEnv,
    _class: JClass,
    req_json: JString,
) -> jstring {
    let req = jstr(&mut env, &req_json);
    to_jstring(&mut env, bridge::execute_tool_json(&req))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeParseInlineTools(
    mut env: JNIEnv,
    _class: JClass,
    raw_text: JString,
) -> jstring {
    let raw = jstr(&mut env, &raw_text);
    to_jstring(&mut env, bridge::parse_inline_tools_json(&raw))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeRunChatTurn(
    mut env: JNIEnv,
    _class: JClass,
    req_json: JString,
    callback: JObject,
) -> jstring {
    let req = jstr(&mut env, &req_json);
    let has_cb = !callback.is_null();
    let res = bridge::run_chat_turn_json(&req, |delta| {
        if !has_cb {
            return;
        }
        if let Ok(jdelta) = env.new_string(delta) {
            let _ = env.call_method(
                &callback,
                "onToken",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&jdelta)],
            );
            let _ = env.delete_local_ref(jdelta);
        }
    });
    to_jstring(&mut env, res)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeGgufStatus(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    to_jstring(&mut env, bridge::gguf_status_json())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeGgufLoad(
    mut env: JNIEnv,
    _class: JClass,
    cfg_json: JString,
) -> jstring {
    let cfg = jstr(&mut env, &cfg_json);
    to_jstring(&mut env, bridge::gguf_load_json(&cfg))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeGgufUnload(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    to_jstring(&mut env, bridge::gguf_unload_json())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeStartEventsWs(
    mut env: JNIEnv,
    _class: JClass,
    backend_url: JString,
    callback: JObject,
) {
    let url = jstr(&mut env, &backend_url);
    let Ok(jvm) = env.get_java_vm() else {
        return;
    };
    let Ok(cb_ref) = env.new_global_ref(callback) else {
        return;
    };
    let handle = spawn_ws_stream(
        url,
        "/ws/events",
        move |payload| {
            if let Ok(mut attach) = jvm.attach_current_thread() {
                if let Ok(jmsg) = attach.new_string(&payload) {
                    let _ = attach.call_method(
                        cb_ref.as_obj(),
                        "onEventFrame",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&jmsg)],
                    );
                }
            }
        },
        |_err| {},
    );
    let slot = EVENTS_WS.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        if let Some(prev) = guard.take() {
            prev.stop();
        }
        *guard = Some(handle);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kumo_mobile_core_KumoCoreNative_nativeStopEventsWs(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Some(slot) = EVENTS_WS.get() {
        if let Ok(mut guard) = slot.lock() {
            if let Some(prev) = guard.take() {
                prev.stop();
            }
        }
    }
}
