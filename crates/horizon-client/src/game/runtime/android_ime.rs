//! The soft keyboard on Android (packaging/android/java/.../HorizonActivity.java):
//! the Java side's invisible text view hands typed text and keys to
//! `nativeText`/`nativeKey`, which queue them for the game thread; the game
//! asks for the keyboard with `show`.
#![cfg(target_os = "android")]
use std::sync::Mutex;

pub(super) enum ImeInput {
    Text(String),
    Backspace,
    Enter,
}

static QUEUE: Mutex<Vec<ImeInput>> = Mutex::new(Vec::new());

pub(super) fn take() -> Vec<ImeInput> {
    std::mem::take(&mut *QUEUE.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

fn push(input: ImeInput) {
    QUEUE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(input);
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_horizonlab_horizon_HorizonActivity_nativeText(
    mut env: jni::JNIEnv,
    _class: jni::objects::JClass,
    text: jni::objects::JString,
) {
    if let Ok(text) = env.get_string(&text) {
        push(ImeInput::Text(text.into()));
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_horizonlab_horizon_HorizonActivity_nativeKey(
    _env: jni::JNIEnv,
    _class: jni::objects::JClass,
    key: jni::sys::jint,
) {
    push(match key {
        1 => ImeInput::Backspace,
        _ => ImeInput::Enter,
    });
}

/// Show or hide the soft keyboard (`HorizonActivity.showKeyboard`).
pub(super) fn show(show: bool) {
    let Some(app) = super::ANDROID_APP.get() else {
        return;
    };
    // SAFETY: the VM and activity pointers android-activity hands out live as long as the app.
    let result = (|| -> jni::errors::Result<()> {
        let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread_permanently()?;
        let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
        env.call_method(&activity, "showKeyboard", "(Z)V", &[jni::objects::JValue::Bool(show.into())])?;
        Ok(())
    })();
    if let Err(e) = result {
        log::warn!("Horizon: soft keyboard: {e}");
    }
}

/// End the activity after the native loop exits (`HorizonActivity.quit`).
pub(crate) fn quit() {
    let Some(app) = super::ANDROID_APP.get() else {
        return;
    };
    let result = (|| -> jni::errors::Result<()> {
        let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread_permanently()?;
        let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
        env.call_method(&activity, "quit", "()V", &[])?;
        Ok(())
    })();
    if let Err(e) = result {
        log::warn!("Horizon: quit: {e}");
        std::process::exit(0);
    }
}

/// Open `dir` (inside the game folder, else the game folder) in the Files app
/// (`HorizonActivity.openGameFolder`).
pub fn open_game_folder(dir: &std::path::Path) {
    let home = std::env::current_dir().unwrap_or_default();
    let rel = dir
        .strip_prefix(&home)
        .ok()
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let Some(app) = super::ANDROID_APP.get() else {
        return;
    };
    let result = (|| -> jni::errors::Result<()> {
        // SAFETY: as in `show`.
        let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread_permanently()?;
        let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
        let rel = env.new_string(rel)?;
        env.call_method(&activity, "openGameFolder", "(Ljava/lang/String;)V", &[jni::objects::JValue::Object(&rel)])?;
        Ok(())
    })();
    if let Err(e) = result {
        log::warn!("Horizon: open folder: {e}");
    }
}

/// The launcher's layout editor over the game (`HorizonActivity.openLayoutEditor`).
pub(super) fn open_layout_editor() {
    call("openLayoutEditor");
}

fn call(method: &str) {
    let Some(app) = super::ANDROID_APP.get() else {
        return;
    };
    let result = (|| -> jni::errors::Result<()> {
        let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread_permanently()?;
        let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
        env.call_method(&activity, method, "()V", &[])?;
        Ok(())
    })();
    if let Err(e) = result {
        log::warn!("Horizon: {method}: {e}");
    }
}

/// Open the profile screen (`HorizonActivity.openProfile`): name and skin.
/// The in-game HUD no longer shows a profile button; the launcher profile page remains.
#[allow(dead_code)]
pub(super) fn open_profile() {
    let Some(app) = super::ANDROID_APP.get() else {
        return;
    };
    // SAFETY: as in `show`.
    let result = (|| -> jni::errors::Result<()> {
        let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread_permanently()?;
        let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
        env.call_method(&activity, "openProfile", "()V", &[])?;
        Ok(())
    })();
    if let Err(e) = result {
        log::warn!("Horizon: profile screen: {e}");
    }
}

/// Capture the mouse pointer (relative movement, no pointer drawn) or let it go
/// (`HorizonActivity.setPointerCapture`).
pub(super) fn pointer_capture(on: bool) {
    let Some(app) = super::ANDROID_APP.get() else {
        return;
    };
    let result = (|| -> jni::errors::Result<()> {
        let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread_permanently()?;
        let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
        env.call_method(&activity, "setPointerCapture", "(Z)V", &[jni::objects::JValue::Bool(on.into())])?;
        Ok(())
    })();
    if let Err(e) = result {
        log::warn!("Horizon: pointer capture: {e}");
    }
}

/// The soft keyboard's height in window pixels (`nativeImeInset`).
static IME_INSET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

#[unsafe(no_mangle)]
extern "system" fn Java_dev_horizonlab_horizon_HorizonActivity_nativeImeInset(
    _env: jni::JNIEnv,
    _class: jni::objects::JClass,
    px: jni::sys::jint,
) {
    IME_INSET.store(px.max(0), std::sync::atomic::Ordering::Relaxed);
}

/// The soft keyboard's height in window pixels, 0 when hidden.
pub(super) fn ime_inset() -> f32 {
    IME_INSET.load(std::sync::atomic::Ordering::Relaxed) as f32
}

/// The system's thermal status (`PowerManager.getCurrentThermalStatus`, 0 none to 6
/// shutdown, -1 unknown) and the battery's temperature in tenths of a degree (-1 unknown),
/// from `HorizonActivity.thermalStatus` and `batteryTenthsC`.
pub(super) fn thermal() -> (i32, i32) {
    let Some(app) = super::ANDROID_APP.get() else {
        return (-1, -1);
    };
    // SAFETY: as in `show`.
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return (-1, -1);
    };
    let Ok(mut env) = vm.attach_current_thread_permanently() else {
        return (-1, -1);
    };
    let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut int = |method: &str| match env.call_method(&activity, method, "()I", &[]).and_then(|v| v.i()) {
        Ok(v) => v,
        Err(_) => {
            // An older APK's activity without the method: nothing left pending.
            let _ = env.exception_clear();
            -1
        }
    };
    (int("thermalStatus"), int("batteryTenthsC"))
}
