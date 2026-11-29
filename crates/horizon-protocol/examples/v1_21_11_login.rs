//! Join an offline 1.21.11 server, answer play keep-alive, write the wire to a directory.
//! `v1_21_11_login.exe <host> <port> <name> <seconds> <capture-dir>`
fn main() {
    let mut args = std::env::args().skip(1);
    let host = args.next().unwrap_or_else(|| "127.0.0.1".into());
    let port = args.next().and_then(|p| p.parse().ok()).unwrap_or(25566);
    let name = args.next().unwrap_or_else(|| "Horizon".into());
    let seconds = args.next().and_then(|p| p.parse().ok()).unwrap_or(20);
    let dir = args.next();
    match horizon_protocol::v1_21_11::hold_play(
        &host,
        port,
        &name,
        std::time::Duration::from_secs(seconds),
    ) {
        Ok(hold) => {
            println!(
                "player:{} packets:{} keep_alives:{} pings:{}",
                hold.player,
                hold.packets.len(),
                hold.keep_alives,
                hold.pings
            );
            println!("close: {}", hold.close);
            if let Some(dir) = dir {
                if let Err(err) = write_capture(&dir, &hold.packets) {
                    eprintln!("capture failed: {err}");
                    std::process::exit(1);
                }
                println!("capture:{dir}");
            }
        }
        Err(err) => {
            eprintln!("login failed: {err}");
            std::process::exit(1);
        }
    }
}

fn write_capture(dir: &str, packets: &[horizon_protocol::v1_21_11::WirePacket]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut lines = String::new();
    for packet in packets {
        lines.push_str(&format!(
            "{{\"dir\":\"{}\",\"id\":{},\"name\":\"{}\",\"len\":{},\"payload_hex\":\"{}\"}}\n",
            packet.direction,
            packet.id,
            packet.name,
            packet.payload.len(),
            hex(&packet.payload)
        ));
    }
    std::fs::write(std::path::Path::new(dir).join("play.jsonl"), lines)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
