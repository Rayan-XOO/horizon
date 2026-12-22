//! The known-packs parity corpus, without a connection or game resources.
use horizon_protocol::buf::{Codec, Reader};
use horizon_protocol::packets::configuration::{SelectKnownPacks, ServerboundKnownPacks};
use std::{
    error::Error,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().collect();
    let mut output = BufWriter::new(File::create(&args[2])?);
    for line in BufReader::new(File::open(&args[1])?).lines() {
        let line = line?;
        let (direction, hex) = line.split_once(' ').ok_or("missing known-packs fixture")?;
        if hex.len() % 2 != 0 {
            return Err("odd hex length".into());
        }
        let bytes = hex
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                u8::from_str_radix(std::str::from_utf8(pair)?, 16).map_err(Box::<dyn Error>::from)
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
        let mut reader = Reader::new(&bytes);
        let count = match direction {
            "sb" => ServerboundKnownPacks::read(&mut reader).map(|p| p.packs.len()),
            "cb" => SelectKnownPacks::read(&mut reader).map(|p| p.packs.len()),
            other => return Err(format!("unknown direction {other}").into()),
        };
        match count {
            Ok(count) => writeln!(output, "OK {} {count}", reader.position())?,
            Err(_) => writeln!(output, "ERR {}", reader.position())?,
        }
    }
    Ok(())
}
