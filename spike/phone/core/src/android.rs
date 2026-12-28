use crate::{app, read_list, test_engine, Player};
use jni::objects::{JClass, JObject, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use std::sync::Mutex;

static PLAYER: Mutex<Option<Player>> = Mutex::new(None);

fn with(work: impl FnOnce(&Player)) {
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        work(player);
    }
}

fn text(env: &mut JNIEnv, value: &JString) -> String {
    env.get_string(value).map(Into::into).unwrap_or_default()
}

#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_init(mut env: JNIEnv, _: JClass, context: JObject, certificates: JString) {
    // The engine looks for trusted certificates where Linux keeps them. This points it to Android's.
    let folder = text(&mut env, &certificates);
    std::env::set_var("SSL_CERT_DIR", folder);
    // For trying it in an emulator behind a proxy: NAME=value lines in the app's own folder
    if let Ok(settings) = std::fs::read_to_string("/data/data/io.github.lutralutraq77.timbre.rusttest/files/env.txt") {
        for (name, value) in settings.lines().filter_map(|line| line.split_once('=')) {
            std::env::set_var(name, value);
        }
    }
    let vm = env.get_java_vm().unwrap();
    let context = env.new_global_ref(context).unwrap();
    // SAFETY: both stay valid as long as the app runs, because the reference is never given back
    unsafe { ndk_context::initialize_android_context(vm.get_java_vm_pointer().cast(), context.as_raw().cast()) };
    std::mem::forget(context);
    std::panic::set_hook(Box::new(|panic| app().log.add(format!("CRASH: {panic}"))));
    app().log.add("started");
}

#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_testEngine(mut env: JNIEnv, _: JClass, list: JString) {
    test_engine(app(), read_list(&text(&mut env, &list)));
}

#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_play(mut env: JNIEnv, _: JClass, list: JString) {
    with(Player::stop);
    match Player::start(app(), read_list(&text(&mut env, &list))) {
        Ok(player) => *PLAYER.lock().unwrap() = Some(player),
        Err(error) => app().log.add(format!("SOUND FAILED: {error}")),
    }
}

#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_pause(_: JNIEnv, _: JClass, paused: bool) {
    with(|player| player.pause(paused));
}

#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_next(_: JNIEnv, _: JClass) {
    with(Player::next);
}

#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_stop(_: JNIEnv, _: JClass) {
    with(Player::stop);
    *PLAYER.lock().unwrap() = None;
}

/// "number, name, seconds, paused, seconds of gaps" with tabs between them, or empty
#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_status(env: JNIEnv, _: JClass) -> jstring {
    let mut line = String::new();
    with(|player| {
        let (index, name, seconds, paused, gaps) = player.status();
        line = format!("{}\t{name}\t{seconds}\t{paused}\t{gaps:.2}", index + 1);
    });
    env.new_string(line).unwrap().into_raw()
}

#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_note(mut env: JNIEnv, _: JClass, line: JString) {
    let line = text(&mut env, &line);
    app().log.add(line);
}

#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_report(env: JNIEnv, _: JClass) -> jstring {
    env.new_string(app().log.text()).unwrap().into_raw()
}

/// Opens an unpacked copy of today's library and logs how much was understood, in numbers only.
#[no_mangle]
pub extern "system" fn Java_test_timbre_Core_openLibrary(mut env: JNIEnv, _: JClass, folder: JString) {
    let (folder, started) = (text(&mut env, &folder), std::time::Instant::now());
    let log = &app().log;
    match timbre_library::open(std::path::Path::new(&folder)) {
        Ok(today) => {
            log.add(format!("TEST 4: opened in {} ms", started.elapsed().as_millis()));
            for line in today.to_string().lines().map(String::from).chain(today.problems()) {
                log.add(format!("TEST 4: {line}"));
            }
        }
        Err(error) => log.add(format!("TEST 4: NOT OPENED: {error}")),
    }
}
