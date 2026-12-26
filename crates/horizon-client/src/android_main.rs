//! Horizon on Android: the crate root of `horizon-android` (a NativeActivity
//! cdylib, ANDROID.md). It sits beside `main.rs` so `mod game;` compiles the
//! same game; this file only replaces `main` with `android_main`.
#![cfg(target_os = "android")]
#![allow(dead_code)]
mod android_crash;
mod android_msa;
mod android_setup;
mod android_user_dirs;
use horizon_client::game;

use horizon_client::{crash, logging};
use horizon_client_render::graphics::GraphicsApi;
use winit::platform::android::activity::AndroidApp;

// MOD_API_LEVEL removed in upstream horizon-mod-package

/// The "Horizon" folder in shared storage when the launcher chose it and it can be written.
fn shared_home(internal: &std::path::Path) -> Option<std::path::PathBuf> {
    let path = std::fs::read_to_string(internal.join("home-path.txt")).ok()?;
    let path = std::path::PathBuf::from(path.trim());
    if path.as_os_str().is_empty() || std::fs::create_dir_all(&path).is_err() {
        return None;
    }
    let probe = path.join(".horizon-write-test");
    std::fs::write(&probe, b"1").ok()?;
    let _ = std::fs::remove_file(probe);
    Some(path)
}

/// The game with the installed mods (wasm packages in horizon-mods/), loaded as on a desktop.
fn run_game() -> horizon_client::Result<()> {
    horizon_mod_host::main_android(Vec::new())
}

/// Called by android-activity on its own thread once the activity starts.
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    // The private app folder keeps the downloaded resources; the playable home holds the files
    // players open by hand and can be moved to a "Horizon" folder named by `home-path.txt`.
    let app_home = app
        .external_data_path()
        .or_else(|| app.internal_data_path())
        .unwrap_or_else(|| "/data/local/tmp/horizon".into());
    let home = app.internal_data_path().and_then(|internal| shared_home(&internal)).unwrap_or_else(|| app_home.clone());
    let _ = std::fs::create_dir_all(&home);
    // SAFETY: nothing else runs yet; the game reads these on this thread.
    unsafe {
        std::env::set_var("HORIZON_HOME", &home);
        if std::env::var_os("HORIZON_RESOURCES").is_none() {
            std::env::set_var("HORIZON_RESOURCES", app_home.join("resources"));
        }
        std::env::set_var("HOME", &home);
        if let Some(internal) = app.internal_data_path() {
            std::env::set_var("HORIZON_CACHE", internal.join("horizon-cache"));
        }
        std::env::set_var("TMPDIR", app.internal_data_path().unwrap_or(home.clone()).join("tmp"));
        // `spikes.txt` in the game folder (a number of milliseconds) turns on HORIZON_SPIKES:
        // frames slower than that log their timings, without a debug build.
        if let Ok(text) = std::fs::read_to_string(home.join("spikes.txt"))
            && text.trim().parse::<f32>().is_ok()
        {
            std::env::set_var("HORIZON_SPIKES", text.trim());
        }
        // `far-cores.txt` (`slow`) turns on HORIZON_FAR_CORES: the far terrain's threads keep
        // off the fastest cores, for the render thread (horizon_threads::far).
        if let Ok(text) = std::fs::read_to_string(home.join("far-cores.txt"))
            && text.trim() == "slow"
        {
            std::env::set_var("HORIZON_FAR_CORES", "slow");
        }
        // `framegen-debug.txt` (`generated` or `motion`) turns on HORIZON_FRAMEGEN_DEBUG:
        // only made frames are shown, to look at frame generation's output on a phone.
        if let Ok(text) = std::fs::read_to_string(home.join("framegen-debug.txt"))
            && matches!(text.trim(), "generated" | "motion")
        {
            std::env::set_var("HORIZON_FRAMEGEN_DEBUG", text.trim());
        }
    }
    let _ = std::fs::create_dir_all(app_home.join("..").join("cache"));
    let _ = std::env::set_current_dir(&home);
    // saves, resourcepacks, shaderpacks, mods and logs go to /sdcard/Horizon next to Download
    // when all-files access is granted (android_user_dirs.rs); the home itself stays private.
    let keep_private = app
        .internal_data_path()
        .is_some_and(|internal| internal.join("user-dirs-private").is_file());
    let user_dirs = android_user_dirs::prepare(&home, &app_home, keep_private);
    // The folders players drop things into, ready in the Files app's Horizon root.
    for dir in ["saves", "resourcepacks", "mods", "shaderpacks"] {
        let _ = std::fs::create_dir_all(horizon_core::user_dirs::folder(&home, dir));
    }
    logging::init(&home, "Render thread");
    match &user_dirs {
        android_user_dirs::Outcome::Public(public) => {
            log::info!("Horizon storage: saves, resourcepacks, shaderpacks, mods and logs in {}", public.display());
        }
        android_user_dirs::Outcome::SharedHome => {
            log::info!("Horizon storage: the game folder is the shared {}", home.display());
        }
        android_user_dirs::Outcome::Private => {
            log::info!("Horizon storage: user folders in the app folder {} (no all-files access, or the app folder was chosen)", home.display());
        }
    }
    // Before the game reads its hooks: the in-world options offer "Open to Bedrock".
    horizon_bedrock::game::register();
    log::info!("Horizon {} (Android) home {}", crash::version(), home.display());
    {
        // What the launcher handed over, so a log shows which layout and button style the game got.
        let skin = home.join("touch_skin");
        let files = std::fs::read_dir(&skin).map(|d| d.count()).unwrap_or(0);
        let diagonals = skin.join("up_left.png").is_file() && skin.join("up_right.png").is_file();
        let hash = std::fs::read_to_string(home.join("touch_skin.loaded")).unwrap_or_default();
        log::info!(
            "Horizon touch: layout file {} (exists {}), skin dir {} ({files} files, diagonals {diagonals}), skin hash {}",
            home.join("touch_layout_v2.json").display(),
            home.join("touch_layout_v2.json").is_file(),
            skin.display(),
            if hash.trim().is_empty() { "-" } else { hash.trim() },
        );
    }
    crash::install(home.clone(), "client");
    if let Some(internal) = app.internal_data_path() {
        android_crash::install(&internal);
    }
    if let Some(internal) = app.internal_data_path() {
        apply_vulkan_driver(&internal);
        apply_safe_mode(&internal, &home);
        android_msa::prepare(&internal, &home);
        // ViaHorizon (the launcher's beta tab): joining 1.20.2–26.2 servers through the
        // protocol adapter.
        if internal.join("no-glow.txt").is_file() {
            // SAFETY: still before the game's threads start.
            unsafe { std::env::set_var("HORIZON_NO_GLOW", "1") };
        }
        if internal.join("viahorizon.txt").is_file() {
            // SAFETY: still before the game's threads start.
            unsafe { std::env::set_var("HORIZON_OLDER_SERVERS", "1") };
            log::info!("ViaHorizon on: servers 1.20.2 to 26.2 can be joined");
        }
    }
    log::info!("CPU: {:?} fast cores of {}", horizon_threads::fast_core_count(), std::thread::available_parallelism().map_or(0, |n| n.get()));
    let _ = game::ANDROID_APP.set(app.clone());
    // A panic here is already in the crash report (crash::install). Catch it so the activity is
    // still finished below: a NativeActivity whose loop died shows a dead window otherwise.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // crash-test.txt in the game folder: a test crash for the launcher's crash window.
        if home.join("crash-test.txt").is_file() {
            // A test crash is not a failed start: it must not turn safe start on.
            clear_launch_marks(&app);
        }
        android_crash::crash_test(&home)?;
        run_game()
    })) {
        Ok(Err(error)) => {
            log::error!("Horizon: {error}");
            crash::report_error(&home, "client", &*error);
            not_a_graphics_failure(&app, &error.to_string());
        }
        Ok(Ok(())) => clear_launch_marks(&app),
        Err(payload) => {
            log::error!("Horizon: the game thread panicked");
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            not_a_graphics_failure(&app, &message);
            android_crash::after_panic();
        }
    }
    logging::flush();
    // Quit Game only leaves the native loop. Finish the activity or the next
    // launch resumes a dead window (black, then it minimizes).
    game::finish_activity();
}

/// `vulkan-driver.txt` in internal storage (Profile -> Graphics driver, experimental) names a
/// custom Vulkan driver `.so` (Turnip). The renderer opens it itself and goes back to the system
/// driver when it can't (wgpu-hal `vulkan/instance.rs`).
///
/// A launch that dies before the game has been up for a while leaves `vulkan-driver.pending`
/// behind; the next launch sees it, turns the custom driver off and leaves a note for the
/// profile screen, so a bad driver can never lock the game out.
fn apply_vulkan_driver(internal: &std::path::Path) {
    let choice = internal.join("vulkan-driver.txt");
    let pending = internal.join("vulkan-driver.pending");
    if pending.exists() {
        let _ = std::fs::remove_file(&pending);
        if choice.exists() {
            log::warn!("Horizon: the custom Vulkan driver did not start last time; back to the system driver");
            let _ = std::fs::rename(&choice, internal.join("vulkan-driver.failed"));
            return;
        }
    }
    let Ok(text) = std::fs::read_to_string(&choice) else {
        return;
    };
    let path = text.trim();
    if path.is_empty() {
        return;
    }
    if !std::path::Path::new(path).is_file() {
        log::warn!("Horizon: Vulkan driver missing: {path}");
        return;
    }
    let _ = std::fs::write(&pending, b"1");
    log::info!("Horizon: custom Vulkan driver {path}");
    // SAFETY: still before any other thread starts.
    unsafe { std::env::set_var("HORIZON_VULKAN_LIB", path) };
    let pending = pending.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(25));
        let _ = std::fs::remove_file(pending);
    });
}

/// The player quit on purpose: however short the launch, it did not fail. Without this, opening
/// the game and quitting twice within 25 seconds turned safe start on.
fn clear_launch_marks(app: &AndroidApp) {
    if let Some(internal) = app.internal_data_path() {
        let _ = std::fs::remove_file(internal.join("launch.pending"));
        let _ = std::fs::remove_file(internal.join("vulkan-driver.pending"));
    }
}

/// A launch that failed for a reason other than the graphics (a mod's files, a world, the
/// network) is no reason for safe start, which only changes the graphics: it is not counted.
/// Native crashes (the driver's own) and failures that name the renderer still count.
fn not_a_graphics_failure(app: &AndroidApp, message: &str) {
    let message = message.to_ascii_lowercase();
    let graphics = message.is_empty()
        || [
            "wgpu", "vulkan", "opengl", "egl", "gpu", "surface", "adapter", "device lost", "shader",
            "pipeline", "renderer", "swapchain", "out of memory",
        ]
        .iter()
        .any(|word| message.contains(word));
    if !graphics {
        log::info!("Horizon: this failure was not the graphics; it does not count toward safe start");
        clear_launch_marks(app);
    }
}

/// Safe start: a launch that died within its first 25 seconds (with the system driver)
/// leaves `launch.pending`; after two such launches in a row the next ones start on
/// OpenGL ES with GPU occlusion culling off. Some drivers (Adreno 740 on certain firmware,
/// Mali on old Android) fail inside Vulkan before the first frame. `safe-mode.txt` in
/// internal storage keeps it on until the profile screen's "Try Vulkan again" deletes it, or
/// the player picks another graphics API in the video settings than the one that failed
/// (`safe-mode.txt` names it): that one is tried, and two more failed launches bring safe
/// start back.
fn apply_safe_mode(internal: &std::path::Path, home: &std::path::Path) {
    let pending = internal.join("launch.pending");
    let forced = internal.join("safe-mode.txt");
    let mut failures: u32 = std::fs::read_to_string(&pending)
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0);
    let chosen = chosen_api(home);
    let version = crash::version();
    if let Ok(note) = std::fs::read_to_string(&forced)
        && note.lines().find_map(|l| l.strip_prefix("version:")) != Some(version.as_str())
        && chosen != GraphicsApi::OpenGl
    {
        // Safe start from another release: this one may have fixed what failed. Tried once; a
        // single failure brings safe start back.
        log::info!("Horizon: safe start was from another version; trying {} again", chosen.label());
        let _ = std::fs::remove_file(&forced);
        failures = 1;
    }
    if let Ok(note) = std::fs::read_to_string(&forced) {
        // A note from before 0.4.6 names no API: only Vulkan picked since lifts it.
        let failed = note
            .lines()
            .find_map(|l| l.strip_prefix("api:"))
            .map(|name| GraphicsApi::from_name(name).unwrap_or_default());
        let changed = match failed {
            Some(failed) => failed != chosen,
            None => chosen == GraphicsApi::Vulkan,
        };
        if chosen != GraphicsApi::OpenGl && changed {
            log::info!(
                "Horizon: {} picked in the video settings after safe start; trying it again",
                chosen.label()
            );
            let _ = std::fs::remove_file(&forced);
            failures = 0;
        }
    }
    let safe = forced.exists() || failures >= 2;
    if failures >= 2 && !forced.exists() {
        let _ = std::fs::write(
            &forced,
            format!(
                "Vulkan failed to start twice; delete this file to try it again\napi:{}\nversion:{}\n",
                chosen.name(),
                version
            ),
        );
    }
    // Which API the previous launch actually started with, so safe start never
    // forces the API that just crashed. OpenGL ES itself fails on some phones
    // (Adreno 644: the terrain program does not link), and forcing it again
    // after a failed OpenGL launch kept the game in a crash loop.
    let api_mark = internal.join("launch.api");
    let last_api = std::fs::read_to_string(&api_mark).unwrap_or_default();
    let last_api = last_api.trim().to_string();
    let mut this_api = match chosen {
        GraphicsApi::OpenGl => "opengl",
        _ => "vulkan",
    };
    if safe && std::env::var_os("HORIZON_GRAPHICS_API").is_none() {
        // Safe start stays on (safe-mode.txt) after a launch that worked. A launch
        // whose predecessor finished leaves launch.pending cleared, so failures is 0:
        // keep the API that last launch used instead of forcing the other one.
        let keep_last = failures == 0 && (last_api == "opengl" || last_api == "vulkan");
        let failed_on_gl = last_api == "opengl" || (last_api.is_empty() && chosen == GraphicsApi::OpenGl);
        if keep_last && last_api == "vulkan" {
            log::warn!("Horizon: safe start, the last launch on Vulkan finished; staying on Vulkan");
            // SAFETY: still before any other thread starts.
            unsafe { std::env::set_var("HORIZON_GRAPHICS_API", "vulkan") };
            this_api = "vulkan";
        } else if keep_last {
            log::warn!("Horizon: safe start (OpenGL ES, no GPU culling), the last launch on OpenGL ES finished");
            // SAFETY: still before any other thread starts.
            unsafe {
                std::env::set_var("HORIZON_GRAPHICS_API", "opengl");
                std::env::set_var("HORIZON_GPU_CULL", "0");
            }
            this_api = "opengl";
        } else if failed_on_gl {
            log::warn!("Horizon: safe start after {failures} failed launches, the last on OpenGL ES; trying Vulkan");
            // SAFETY: still before any other thread starts.
            unsafe { std::env::set_var("HORIZON_GRAPHICS_API", "vulkan") };
            this_api = "vulkan";
        } else {
            log::warn!("Horizon: safe start (OpenGL ES, no GPU culling) after {failures} failed launches");
            // SAFETY: still before any other thread starts.
            unsafe {
                std::env::set_var("HORIZON_GRAPHICS_API", "opengl");
                std::env::set_var("HORIZON_GPU_CULL", "0");
            }
            this_api = "opengl";
        }
    }
    let _ = std::fs::write(&api_mark, this_api);
    let _ = std::fs::write(&pending, format!("{}", failures + 1));
    // Cleared once the renderer has drawn 120 frames (game/perf_log.rs): a launch that dies
    // creating its pipelines counts, however long the loading took.
    // SAFETY: still before any other thread starts.
    unsafe { std::env::set_var("HORIZON_LAUNCH_PENDING", &pending) };
}

/// The graphics API the video settings name (horizon-graphics.txt in the game folder, which
/// `Settings::load` reads beside options.txt), read by the game's own parser: Auto when unset.
fn chosen_api(home: &std::path::Path) -> GraphicsApi {
    std::fs::read_to_string(home.join(horizon_client_render::graphics::FILE))
        .map(|text| horizon_client_render::graphics::Graphics::parse(&text).api)
        .unwrap_or_default()
}
