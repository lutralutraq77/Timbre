//! Lets the Java side of the Android app call the core. All the thinking happens in `rust/core`.
//! Answers begin with "=", or with "!" and what went wrong, as the screens expect them.

use jni::objects::{JClass, JObject, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use timbre_core::Core;

static CORE: OnceLock<Core> = OnceLock::new();

fn text(env: &mut JNIEnv, value: &JString) -> String {
    env.get_string(value).map(Into::into).unwrap_or_default()
}

fn give(env: &JNIEnv, text: &str) -> jstring {
    env.new_string(text).map_or(std::ptr::null_mut(), |text| text.into_raw())
}

fn answer(env: &JNIEnv, work: impl FnOnce(&Core) -> Result<Value, String>) -> jstring {
    match CORE.get().ok_or("Timbre hasn't started yet.".to_string()).and_then(work) {
        Ok(value) => give(env, &format!("={value}")),
        Err(error) => give(env, &format!("!{error}")),
    }
}

/// `settings` holds NAME=value lines, for trying the app in an emulator
#[no_mangle]
pub extern "system" fn Java_timbre_Core_start(mut env: JNIEnv, _: JClass, context: JObject, certificates: JString, folder: JString, scratch: JString, settings: JString) -> jstring {
    // The engine looks for trusted certificates where Linux keeps them. This points it to Android's.
    std::env::set_var("SSL_CERT_DIR", text(&mut env, &certificates));
    for (name, value) in text(&mut env, &settings).lines().filter_map(|line| line.split_once('=')) {
        std::env::set_var(name, value);
    }
    let (folder, scratch) = (PathBuf::from(text(&mut env, &folder)), PathBuf::from(text(&mut env, &scratch)));
    let (Ok(vm), Ok(context)) = (env.get_java_vm(), env.new_global_ref(context)) else { return give(&env, "!Android didn't let Timbre start.") };
    // SAFETY: both stay valid as long as the app runs, because the reference is never given back.
    // Java calls this once.
    unsafe { ndk_context::initialize_android_context(vm.get_java_vm_pointer().cast(), context.as_raw().cast()) };
    std::mem::forget(context);

    let crashed = scratch.join("crash.txt");
    let before = std::fs::read_to_string(&crashed).ok();
    std::panic::set_hook(Box::new(move |panic| {
        let _ = std::fs::write(&crashed, panic.to_string());
        if let Some(core) = CORE.get() {
            core.log().add(format!("CRASH: {panic}"));
        }
    }));
    match Core::start(&folder, &scratch) {
        Ok(core) => {
            if let Some(crash) = before {
                core.log().add(format!("The app stopped earlier, because of: {crash}"));
                let _ = std::fs::remove_file(scratch.join("crash.txt"));
            }
            core.run();
            let _ = CORE.set(core);
            give(&env, "=null")
        }
        Err(error) => give(&env, &format!("!{error}")),
    }
}

#[no_mangle]
pub extern "system" fn Java_timbre_Core_tell(mut env: JNIEnv, _: JClass, name: JString, about: JString) -> jstring {
    let (name, about) = (text(&mut env, &name), text(&mut env, &about));
    answer(&env, |core| core.tell(&name, &about))
}

#[no_mangle]
pub extern "system" fn Java_timbre_Core_ask(mut env: JNIEnv, _: JClass, name: JString, about: JString) -> jstring {
    let (name, about) = (text(&mut env, &name), text(&mut env, &about));
    answer(&env, |core| core.ask(&name, &about))
}

/// What the lock screen shows
#[no_mangle]
pub extern "system" fn Java_timbre_Core_status(env: JNIEnv, _: JClass) -> jstring {
    answer(&env, |core| Ok(shown(&core.player.status())))
}

fn shown(status: &timbre_core::Status) -> Value {
    let Some(song) = &status.song else { return Value::Null };
    json!({
        "title": song.title, "artist": song.artist, "album": song.album, "artwork": song.artwork,
        "playing": status.playing, "loading": status.loading,
        "elapsed": (status.elapsed * 1000.0) as i64, "duration": (status.duration * 1000.0) as i64,
    })
}

#[no_mangle]
pub extern "system" fn Java_timbre_Core_takeOver(mut env: JNIEnv, _: JClass, folder: JString) -> jstring {
    let folder = text(&mut env, &folder);
    answer(&env, |core| core.take_over(Path::new(&folder)).map(Value::from))
}

#[no_mangle]
pub extern "system" fn Java_timbre_Core_save(_: JNIEnv, _: JClass) {
    if let Some(core) = CORE.get() {
        core.save();
    }
}

#[no_mangle]
pub extern "system" fn Java_timbre_Core_note(mut env: JNIEnv, _: JClass, line: JString) {
    let line = text(&mut env, &line);
    if let Some(core) = CORE.get() {
        core.log().add(line);
    }
}

#[no_mangle]
pub extern "system" fn Java_timbre_Core_report(env: JNIEnv, _: JClass) -> jstring {
    give(&env, &CORE.get().map(|core| core.log().text()).unwrap_or_default())
}
