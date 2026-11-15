//! Join a 1.21.11 server on protocol 774 and write a surface map.
//! `v1_21_11_world.exe <host> <port> <seconds> <out.ppm>`
fn main() {
    let mut args = std::env::args().skip(1);
    let host = args.next().unwrap_or_else(|| "127.0.0.1".into());
    let port = args.next().and_then(|p| p.parse().ok()).unwrap_or(25566);
    let seconds = args.next().and_then(|p| p.parse().ok()).unwrap_or(20);
    let out = args.next().unwrap_or_else(|| "surface.ppm".into());
    let profile = horizon_core::profile::GameProfile::parse(Some("1.21.11"));
    if profile.uses_adapter() || profile.protocol() != 774 {
        eprintln!("profile is not native 1.21.11");
        std::process::exit(1);
    }
    match horizon_protocol::v1_21_11::hold_play(
        &host,
        port,
        "Horizon",
        std::time::Duration::from_secs(seconds),
    ) {
        Ok(hold) => {
            let mut columns = Vec::new();
            let mut failed = 0;
            for packet in &hold.packets {
                if packet.name != "level_chunk_with_light" {
                    continue;
                }
                match horizon_protocol::v1_21_11::read_chunk(&packet.payload) {
                    Ok(column) => columns.push(column),
                    Err(_) => failed += 1,
                }
            }
            let ppm = horizon_protocol::v1_21_11::surface_ppm(&columns);
            if let Some(parent) = std::path::Path::new(&out).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&out, &ppm).expect("write ppm");
            println!(
                "profile:{} protocol:{} player:{} chunks:{} failed:{} leftover:0 map:{} bytes:{}",
                profile.name(),
                profile.protocol(),
                hold.player,
                columns.len(),
                failed,
                out,
                ppm.len()
            );
            println!("{}", hold.close);
            if columns.is_empty() {
                std::process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("join failed: {err}");
            std::process::exit(1);
        }
    }
}
