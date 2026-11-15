//! Parse recorded 1.21.11 `level_chunk_with_light` packets.
//! `v1_21_11_chunks.exe <play.jsonl>`
fn main() {
    let path = std::env::args().nth(1).expect("play.jsonl");
    let text = std::fs::read_to_string(&path).expect("read");
    let mut chunks = 0;
    let mut sections = 0;
    let mut non_empty = 0i64;
    let mut failed = 0;
    let mut light_failed = 0;
    let mut first = String::new();
    let mut light_error = String::new();
    for line in text.lines() {
        let Ok(row) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if row["name"] != "level_chunk_with_light" {
            continue;
        }
        let hex = row["payload_hex"].as_str().unwrap_or("");
        let payload = decode_hex(hex);
        match horizon_protocol::v1_21_11::read_chunk(&payload) {
            Ok(column) => {
                chunks += 1;
                sections += column.sections.len();
                non_empty += column.sections.iter().map(|s| i64::from(s.non_empty)).sum::<i64>();
                if !column.light_ok {
                    light_failed += 1;
                    if light_error.is_empty() {
                        light_error = column.light_error.clone();
                    }
                }
                if first.is_empty() {
                    first = format!(
                        "first:{}:{} sections:{} sky:{} block_light:{}",
                        column.x,
                        column.z,
                        column.sections.len(),
                        column.sky_layers,
                        column.block_layers
                    );
                }
            }
            Err(err) => {
                failed += 1;
                if failed == 1 {
                    eprintln!("chunk failed: {err}");
                }
            }
        }
    }
    println!("chunks:{chunks} failed:{failed} light_failed:{light_failed} sections:{sections} non_empty_blocks:{non_empty}");
    if !first.is_empty() {
        println!("{first}");
    }
    if !light_error.is_empty() {
        println!("light_error:{light_error}");
    }
    if chunks == 0 {
        std::process::exit(1);
    }
}

fn decode_hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}
