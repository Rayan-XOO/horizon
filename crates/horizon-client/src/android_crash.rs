//! What the launcher shows after the game ended with an error (CrashActivity.java).
//!
//! The game runs in its own process, so the launcher outlives it. On a panic or a fatal error
//! this writes `crash-last.txt` in the app's internal storage (reason, module, file, stack, and
//! whether the world was saved first); the launcher reads it and shows the crash window. A
//! signal or a kill leaves no file: the launcher asks the system how the process died instead.
//!
//! `crash-test.txt` in the game folder makes the next start fail on purpose, once.
use horizon_client::crash;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

static INTERNAL: OnceLock<PathBuf> = OnceLock::new();
static WRITTEN: AtomicBool = AtomicBool::new(false);
/// Message, `file:line`, stack of the last panic seen on any thread.
static PANIC: Mutex<Option<(String, String, String)>> = Mutex::new(None);

/// Set when the world's emergency save (game/autosave.rs) got the world to disk.
pub static SAVED: AtomicBool = AtomicBool::new(false);

pub fn install(internal: &Path) {
    let _ = INTERNAL.set(internal.to_path_buf());
    let _ = std::fs::remove_file(internal.join("crash-last.txt"));
    crash::on_report(report_hook);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".to_owned());
        let at = info
            .location()
            .map(|l| format!("{}:{}", short_file(l.file()), l.line()))
            .unwrap_or_else(|| "-".to_owned());
        let stack = crash::stack_lines(&std::backtrace::Backtrace::force_capture().to_string(), true);
        if let Ok(mut slot) = PANIC.lock() {
            *slot = Some((message, at, stack));
        }
        previous(info);
    }));
}

/// A file path as the dialog shows it: from the crate's `src/` on (`render/bootstrap.rs:218`).
fn short_file(path: &str) -> &str {
    match path.rsplit_once("/src/") {
        Some((_, rest)) => rest,
        None => path,
    }
}

/// From a report: the first `function (file:line:col)` frame gives module and file.
fn report_hook(_home: &Path, report: &crash::Report) {
    let first = report.stack.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let (function, place) = match first.split_once(" (") {
        Some((f, p)) => (f.trim(), p.trim_end_matches(')')),
        None => (first.trim(), ""),
    };
    let module = function.split("::").next().filter(|m| !m.is_empty()).unwrap_or("horizon_client");
    let mut file = place.to_owned();
    // `src/render/bootstrap.rs:218:9` -> `render/bootstrap.rs:218`
    if let Some(i) = file.rfind(':')
        && file[..i].contains(':')
    {
        file.truncate(i);
    }
    let file = short_file(&file).to_owned();
    let first_line = report.error.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_owned();
    // A panic message is `panicked at file:line:col:` and then the text: the text is the reason.
    let reason = if first_line.starts_with("panicked") {
        report.error.lines().skip(1).find(|l| !l.trim().is_empty()).unwrap_or(&first_line).to_owned()
    } else {
        first_line
    };
    let exit = if report.description == "Fatal error" { 1 } else { 101 };
    write(exit, &reason, module, if file.is_empty() { "-" } else { &file }, &report.stack);
}

/// The panic left `run_with` without a report (a panic off the main thread only logs): write one
/// from what the hook kept.
pub fn after_panic() {
    // The frame that panicked saved the world on its way out (game/autosave.rs)?
    if horizon_client::game::EMERGENCY_SAVED.load(Ordering::SeqCst) {
        mark_saved();
    }
    if WRITTEN.load(Ordering::SeqCst) {
        return;
    }
    let slot = PANIC.lock().ok().and_then(|mut s| s.take());
    match slot {
        Some((message, at, stack)) => {
            let module = stack
                .lines()
                .next()
                .and_then(|l| l.split("::").next())
                .filter(|m| !m.is_empty() && !m.contains(' '))
                .unwrap_or("horizon_client")
                .to_owned();
            write(101, &message, &module, &at, &stack)
        }
        None => write(101, "The game thread panicked", "horizon_client", "-", ""),
    }
}

fn write(exit: i32, reason: &str, module: &str, file: &str, stack: &str) {
    let Some(internal) = INTERNAL.get() else { return };
    if WRITTEN.swap(true, Ordering::SeqCst) {
        return;
    }
    let reason = reason.replace('\n', " ");
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let saved = if SAVED.load(Ordering::SeqCst) { "yes" } else { "no" };
    let text = format!(
        "time: {time}\nexit: {exit}\nreason: {reason}\nmodule: {module}\nfile: {file}\nsaved: {saved}\n---\n{stack}\n"
    );
    let _ = std::fs::write(internal.join("crash-last.txt"), text);
}

/// The world was saved by the emergency save after the report was written: say so.
pub fn mark_saved() {
    SAVED.store(true, Ordering::SeqCst);
    let Some(internal) = INTERNAL.get() else { return };
    let path = internal.join("crash-last.txt");
    if let Ok(text) = std::fs::read_to_string(&path) {
        let _ = std::fs::write(&path, text.replacen("saved: no", "saved: yes", 1));
    }
}

/// `crash-test.txt` in the game folder: crashes this start, once (the file is deleted first).
/// Its text picks how: `panic` (the default), `error` (a fatal error, such as the renderer not
/// starting), `native` (the process aborts, as a driver crash does).
pub fn crash_test(home: &Path) -> horizon_client::Result<()> {
    let file = home.join("crash-test.txt");
    let Ok(text) = std::fs::read_to_string(&file) else { return Ok(()) };
    let _ = std::fs::remove_file(&file);
    log::warn!("Horizon: crash-test.txt asks for a test crash ({})", text.trim());
    match text.trim() {
        "native" | "segv" | "abort" => unsafe { libc::abort() },
        "error" | "renderer" => {
            #[derive(Debug)]
            struct Test;
            impl std::fmt::Display for Test {
                fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                    f.write_str("Renderer initialization failed (crash-test.txt)")
                }
            }
            impl std::error::Error for Test {}
            Err(Box::new(Test))
        }
        _ => panic!("Crash test requested by crash-test.txt"),
    }
}
