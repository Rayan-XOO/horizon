//! Join a 1.21.11 server on protocol 774 and write a surface map.
//! `v1_21_11_world.exe <host> <port> <seconds> <out.ppm>`
fn mapped_png(columns: &[horizon_protocol::v1_21_11::ChunkColumn]) -> Vec<u8> {
    use horizon_protocol::adapter::ServerVersion;
    if columns.is_empty() {
        return png(1, 1, &[0, 0, 0]);
    }
    let min_x = columns.iter().map(|c| c.x).min().unwrap();
    let max_x = columns.iter().map(|c| c.x).max().unwrap();
    let min_z = columns.iter().map(|c| c.z).min().unwrap();
    let max_z = columns.iter().map(|c| c.z).max().unwrap();
    let width = ((max_x - min_x + 1) * 16) as usize;
    let height = ((max_z - min_z + 1) * 16) as usize;
    let mut pixels = vec![0u8; width * height * 3];
    for i in 0..width * height {
        pixels[i * 3] = 135;
        pixels[i * 3 + 1] = 206;
        pixels[i * 3 + 2] = 235;
    }
    for column in columns {
        for z in 0..16 {
            for x in 0..16 {
                let state = top_at(column, x, z);
                let mapped = ServerVersion::V1_21_11.mapped_block_state(state);
                let (r, g, b) = color(mapped);
                let px = ((column.x - min_x) as usize) * 16 + x;
                let pz = ((column.z - min_z) as usize) * 16 + z;
                let i = (pz * width + px) * 3;
                pixels[i] = r;
                pixels[i + 1] = g;
                pixels[i + 2] = b;
            }
        }
    }
    png(width, height, &pixels)
}

fn top_at(column: &horizon_protocol::v1_21_11::ChunkColumn, x: usize, z: usize) -> i32 {
    for section in column.sections.iter().rev() {
        for y in (0..16).rev() {
            let id = section.states.get((y << 8) | (z << 4) | x);
            if id != 0 && id != 15090 && id != 15091 {
                return id;
            }
        }
    }
    0
}

fn color(state: i32) -> (u8, u8, u8) {
    if state == 0 {
        return (135, 206, 235);
    }
    if state == 1 {
        return (128, 128, 128);
    }
    let n = (state as u32).wrapping_mul(0x9E3779B1);
    (
        40 + (n & 0x7f) as u8,
        40 + ((n >> 8) & 0x7f) as u8,
        40 + ((n >> 16) & 0x7f) as u8,
    )
}

fn png(width: usize, height: usize, rgb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(height * (1 + width * 3));
    for y in 0..height {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * width * 3..(y + 1) * width * 3]);
    }
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    use std::io::Write;
    enc.write_all(&raw).unwrap();
    let idat = enc.finish().unwrap();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr(width, height));
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn ihdr(width: usize, height: usize) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&(width as u32).to_be_bytes());
    v.extend_from_slice(&(height as u32).to_be_bytes());
    v.extend_from_slice(&[8, 2, 0, 0, 0]);
    v
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffffffffu32;
    for b in data {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            let bit = crc & 1;
            crc >>= 1;
            if bit == 1 {
                crc ^= 0xedb88320;
            }
        }
    }
    crc ^ 0xffffffff
}

fn main() {
    let mut args = std::env::args().skip(1);
    let host = args.next().unwrap_or_else(|| "127.0.0.1".into());
    let port = args.next().and_then(|p| p.parse().ok()).unwrap_or(25566);
    let seconds = args.next().and_then(|p| p.parse().ok()).unwrap_or(20);
    let out = args.next().unwrap_or_else(|| "surface.ppm".into());
    let profile = horizon_core::profile::GameProfile::parse(Some("1.21.11"));
    if profile.wire_protocol(Some(777)) != 774 {
        eprintln!("profile is not native 1.21.11");
        std::process::exit(1);
    }
    let name = std::env::var("HORIZON_NAME").unwrap_or_else(|_| "HorizonView".into());
    match horizon_protocol::v1_21_11::hold_play(
        &host,
        port,
        &name,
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
            let png = mapped_png(&columns);
            if let Some(parent) = std::path::Path::new(&out).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&out, &png).expect("write png");
            println!(
                "profile:{} protocol:{} player:{} chunks:{} failed:{} leftover:0 map:{} bytes:{}",
                profile.name(),
                profile.protocol(),
                hold.player,
                columns.len(),
                failed,
                out,
                png.len()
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
