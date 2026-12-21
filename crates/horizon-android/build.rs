//! Android: bionic gives a process only 128 pthread TLS keys, and Rust's `thread_local!` on
//! Android (minSdk 26, no native ELF TLS) takes one key per static. After the upstream merge
//! the game has a few hundred of them, so entering a world aborted with
//! "fatal runtime error: out of TLS keys". `tls_keys.c` wraps pthread_key_* inside
//! libhorizon.so and keeps every thread local of this library in one per-thread table behind
//! a single real key.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=tls_keys.c");
    // HEAD itself does not change on a commit of the same branch: watch the branch ref
    // (and packed-refs) too, so HORIZON_BUILD_REV follows every commit.
    let git_path = |what: &str| {
        Command::new("git")
            .args(["rev-parse", "--git-path", what])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let branch = Command::new("git")
        .args(["symbolic-ref", "-q", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    for what in [Some("HEAD".to_string()), branch, Some("packed-refs".to_string())]
        .into_iter()
        .flatten()
    {
        if let Some(path) = git_path(&what)
            && PathBuf::from(&path).exists()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    let rev = Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    println!("cargo:rustc-env=HORIZON_BUILD_REV={rev}");
    let target = env::var("TARGET").unwrap_or_default();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out.join("tls_keys.o");
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());

    // Compiler: $CC_<target>, else the NDK clang for this target (API 26, as -P 26).
    let cc_env = format!("CC_{}", target.replace('-', "_"));
    let mut cc = env::var(&cc_env).or_else(|_| env::var("CC")).ok();
    if cc.is_none() {
        let ndk = env::var("ANDROID_NDK_HOME")
            .or_else(|_| env::var("ANDROID_NDK_ROOT"))
            .expect("ANDROID_NDK_HOME for the Android TLS shim");
        let clang = match target.as_str() {
            "armv7-linux-androideabi" => "armv7a-linux-androideabi26-clang".to_string(),
            t => format!("{t}26-clang"),
        };
        let dir = PathBuf::from(ndk).join("toolchains/llvm/prebuilt");
        let host = std::fs::read_dir(&dir)
            .expect("NDK prebuilt toolchains")
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .next()
            .expect("NDK host toolchain");
        cc = Some(host.join("bin").join(clang).to_string_lossy().into_owned());
    }
    let status = Command::new(cc.unwrap())
        .args(["-c", "-O2", "-fPIC", "-fvisibility=hidden"])
        .arg(manifest.join("tls_keys.c"))
        .arg("-o")
        .arg(&obj)
        .status()
        .expect("run the C compiler for tls_keys.c");
    assert!(status.success(), "compiling tls_keys.c failed");

    println!("cargo:rustc-link-arg={}", obj.display());
    for f in ["pthread_key_create", "pthread_key_delete", "pthread_getspecific", "pthread_setspecific"] {
        println!("cargo:rustc-link-arg=-Wl,--wrap={f}");
    }
}
