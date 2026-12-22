//! "Open to Bedrock" in the game (`horizon_hooks::crossplay`): the in-world options open the
//! world shown to LAN guests to Bedrock players too. The host runs on its own threads and joins
//! the world's LAN port over loopback, one offline Java session per Bedrock player.
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::Mutex;

use horizon_hooks::crossplay::{self, Bridge, Open, State};

use crate::host::{self, Host, HostConfig};

struct Bedrock {
    host: Mutex<Option<(Host, String, u16)>>,
}

static BEDROCK: Bedrock = Bedrock { host: Mutex::new(None) };

/// Offers the bridge to the game. Before the game starts.
pub fn register() {
    let _ = crossplay::register(&BEDROCK);
}

impl Bridge for Bedrock {
    fn open(&self, open: Open) -> State {
        crate::set_java_data(open.resources.clone(), &open.language);
        let mut slot = self.host.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((old, ..)) = slot.take() {
            old.stop();
        }
        let port = crate::DEFAULT_PORT;
        let cfg = HostConfig {
            port,
            media_port: None,
            name: open.name,
            public_ip: None,
            java: Some(("127.0.0.1".into(), open.java_port)),
            dir: open.game_dir,
            jwks: None,
            fetch_jwks: Some(fetch_jwks),
            admit: Some(crossplay::admit),
            lan: true,
        };
        let running = host::start(cfg);
        let status = running.status();
        if !status.listening {
            let why = status.error.unwrap_or_else(|| "the Bedrock ports did not open".into());
            running.stop();
            return State::Failed(why);
        }
        let address = host_name(lan_ip());
        let state = State::Open { address: address.clone(), port, players: status.players };
        *slot = Some((running, address, port));
        state
    }

    fn close(&self) {
        let host = self.host.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some((host, ..)) = host {
            // Its loop ends within a few milliseconds; the sessions close with it.
            std::thread::spawn(move || host.stop());
        }
    }

    fn state(&self) -> State {
        let slot = self.host.lock().unwrap_or_else(|e| e.into_inner());
        match slot.as_ref() {
            None => State::Off,
            Some((host, address, port)) => {
                let status = host.status();
                match status.error {
                    Some(why) if !status.listening => State::Failed(why),
                    _ => State::Open { address: address.clone(), port: *port, players: status.players },
                }
            }
        }
    }
}

/// This device's address on the local network: the one a route out would leave from (no packet
/// is sent). None without a network.
fn lan_ip() -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    sock.connect((Ipv4Addr::new(10, 255, 255, 255), 9)).ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

/// A host name for `ip`: Bedrock refuses a bare IP address, and nip.io names resolve to the
/// address they spell (`192-168-0-6.nip.io` is 192.168.0.6).
fn host_name(ip: Option<Ipv4Addr>) -> String {
    match ip {
        Some(ip) => format!("{}.nip.io", ip.to_string().replace('.', "-")),
        None => "localhost".into(),
    }
}

/// Mojang's token keys, which prove who a Bedrock player is (`mojang::verify_token`).
fn fetch_jwks() -> Option<crate::mojang::Jwks> {
    let body = ureq::get(crate::mojang::JWKS_URL)
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .ok()?
        .into_string()
        .ok()?;
    crate::mojang::Jwks::parse(&body).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_names_spell_the_address() {
        assert_eq!(host_name(Some(Ipv4Addr::new(192, 168, 0, 6))), "192-168-0-6.nip.io");
        assert_eq!(host_name(None), "localhost");
    }
}
