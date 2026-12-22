//! A Bedrock server for trying the bridge from a phone. With `HORIZON_JAVA_SERVER=host:port` it
//! puts Bedrock players into that Java server's world (offline mode); without it, into a flat
//! test world.
//!
//! `horizon-bedrock-probe [port] [media port]`, then on the phone: Play → Servers → Add Server,
//! this computer's address and the port (19132 by default). `HORIZON_PUBLIC_IP` when forwarded
//! (NAT, containers).

use horizon_bedrock::host::{self, HostConfig, HostStatus};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

/// The bridge logs through `log`; the probe prints it.
struct Stdout;

impl log::Log for Stdout {
    fn enabled(&self, meta: &log::Metadata) -> bool {
        meta.target().starts_with("horizon")
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            println!("{}", record.args());
        }
    }
    fn flush(&self) {}
}

static STDOUT: Stdout = Stdout;

fn main() {
    if log::set_logger(&STDOUT).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let port: u16 = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(horizon_bedrock::DEFAULT_PORT);
    let media_port: Option<u16> = std::env::args().nth(2).and_then(|p| p.parse().ok());
    let java = std::env::var("HORIZON_JAVA_SERVER").ok().and_then(|s| {
        let (host, port) = s.rsplit_once(':')?;
        Some((host.to_string(), port.parse().ok()?))
    });
    let cfg = HostConfig {
        port,
        media_port,
        name: "Horizon (Bedrock test)".into(),
        public_ip: std::env::var("HORIZON_PUBLIC_IP").ok().and_then(|ip| ip.parse().ok()),
        java,
        dir: ".".into(),
        jwks: None,
        fetch_jwks: Some(host::fetch_jwks),
        admit: None,
        lan: std::env::var_os("HORIZON_BEDROCK_LAN").is_some(),
    };
    if let Err(e) = host::run(&cfg, &AtomicBool::new(false), &Mutex::new(HostStatus::default())) {
        eprintln!("cannot listen on port {port}: {e}");
        std::process::exit(1);
    }
}
