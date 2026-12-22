//! NBT, as far as the bridge needs it: reading the big-endian files Geyser's data comes in, and
//! writing Bedrock's network flavour (little-endian, var-int lengths).

use std::collections::BTreeMap;

use crate::io::{Reader, Res, Short, Writer};

#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List(Vec<Tag>),
    /// Keys in order, as Bedrock compares block states by their sorted form.
    Compound(BTreeMap<String, Tag>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl Tag {
    pub fn get(&self, key: &str) -> Option<&Tag> {
        match self {
            Tag::Compound(m) => m.get(key),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Tag::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Tag]> {
        match self {
            Tag::List(l) => Some(l),
            _ => None,
        }
    }

    pub fn compound(entries: impl IntoIterator<Item = (&'static str, Tag)>) -> Tag {
        Tag::Compound(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn id(&self) -> u8 {
        match self {
            Tag::Byte(_) => 1,
            Tag::Short(_) => 2,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Float(_) => 5,
            Tag::Double(_) => 6,
            Tag::ByteArray(_) => 7,
            Tag::String(_) => 8,
            Tag::List(_) => 9,
            Tag::Compound(_) => 10,
            Tag::IntArray(_) => 11,
            Tag::LongArray(_) => 12,
        }
    }
}

/// Reads big-endian NBT (Java's, and Geyser's data files): the root tag, its name dropped.
pub fn read_be(data: &[u8]) -> Res<Tag> {
    read(data, false)
}

/// Reads little-endian NBT with fixed-width lengths (Bedrock's disk format; Geyser's item
/// components).
pub fn read_le(data: &[u8]) -> Res<Tag> {
    read(data, true)
}

fn read(data: &[u8], le: bool) -> Res<Tag> {
    let mut r = Be { data, at: 0, le };
    let id = r.u8()?;
    let len = r.u16()? as usize;
    r.take(len)?;
    r.payload(id, 0)
}

struct Be<'a> {
    data: &'a [u8],
    at: usize,
    le: bool,
}

const MAX_DEPTH: usize = 64;

impl Be<'_> {
    fn take(&mut self, n: usize) -> Res<&[u8]> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.data.len()).ok_or(Short("nbt"))?;
        let s = &self.data[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Res<u16> {
        let b: [u8; 2] = self.take(2)?.try_into().unwrap();
        Ok(if self.le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }
    fn i32(&mut self) -> Res<i32> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(if self.le { i32::from_le_bytes(b) } else { i32::from_be_bytes(b) })
    }
    fn i64(&mut self) -> Res<i64> {
        let b: [u8; 8] = self.take(8)?.try_into().unwrap();
        Ok(if self.le { i64::from_le_bytes(b) } else { i64::from_be_bytes(b) })
    }
    fn len(&mut self) -> Res<usize> {
        usize::try_from(self.i32()?).map_err(|_| Short("nbt length"))
    }
    fn string(&mut self) -> Res<String> {
        let n = self.u16()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn payload(&mut self, id: u8, depth: usize) -> Res<Tag> {
        if depth > MAX_DEPTH {
            return Err(Short("nbt too deep"));
        }
        Ok(match id {
            1 => Tag::Byte(self.u8()? as i8),
            2 => Tag::Short(self.u16()? as i16),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(self.i64()?),
            5 => Tag::Float(f32::from_bits(self.i32()? as u32)),
            6 => Tag::Double(f64::from_bits(self.i64()? as u64)),
            7 => {
                let n = self.len()?;
                Tag::ByteArray(self.take(n)?.to_vec())
            }
            8 => Tag::String(self.string()?),
            9 => {
                let elem = self.u8()?;
                let n = self.len()?;
                let mut v = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    v.push(self.payload(elem, depth + 1)?);
                }
                Tag::List(v)
            }
            10 => {
                let mut m = BTreeMap::new();
                loop {
                    let t = self.u8()?;
                    if t == 0 {
                        break;
                    }
                    let k = self.string()?;
                    m.insert(k, self.payload(t, depth + 1)?);
                }
                Tag::Compound(m)
            }
            11 => {
                let n = self.len()?;
                Tag::IntArray((0..n).map(|_| self.i32()).collect::<Res<_>>()?)
            }
            12 => {
                let n = self.len()?;
                Tag::LongArray((0..n).map(|_| self.i64()).collect::<Res<_>>()?)
            }
            _ => return Err(Short("nbt tag type")),
        })
    }
}

/// Writes `tag` as little-endian NBT (Bedrock's item user data), the root with an empty name.
pub fn write_le(tag: &Tag) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(tag.id());
    le_string(&mut w, "");
    le_payload(&mut w, tag);
    w.buf
}

fn le_string(w: &mut Writer, s: &str) {
    w.u16_le(s.len() as u16);
    w.bytes(s.as_bytes());
}

fn le_payload(w: &mut Writer, tag: &Tag) {
    match tag {
        Tag::Byte(v) => {
            w.u8(*v as u8);
        }
        Tag::Short(v) => {
            w.bytes(&v.to_le_bytes());
        }
        Tag::Int(v) => {
            w.bytes(&v.to_le_bytes());
        }
        Tag::Long(v) => {
            w.bytes(&v.to_le_bytes());
        }
        Tag::Float(v) => {
            w.bytes(&v.to_le_bytes());
        }
        Tag::Double(v) => {
            w.bytes(&v.to_le_bytes());
        }
        Tag::ByteArray(b) => {
            w.bytes(&(b.len() as i32).to_le_bytes());
            w.bytes(b);
        }
        Tag::String(s) => le_string(w, s),
        Tag::List(l) => {
            w.u8(l.first().map_or(0, Tag::id));
            w.bytes(&(l.len() as i32).to_le_bytes());
            for t in l {
                le_payload(w, t);
            }
        }
        Tag::Compound(m) => {
            for (k, v) in m {
                w.u8(v.id());
                le_string(w, k);
                le_payload(w, v);
            }
            w.u8(0);
        }
        Tag::IntArray(a) => {
            w.bytes(&(a.len() as i32).to_le_bytes());
            for v in a {
                w.bytes(&v.to_le_bytes());
            }
        }
        Tag::LongArray(a) => {
            w.bytes(&(a.len() as i32).to_le_bytes());
            for v in a {
                w.bytes(&v.to_le_bytes());
            }
        }
    }
}

/// Reads Bedrock's network NBT (a client's BlockEntityData): the root tag, its name dropped.
pub fn read_network(r: &mut Reader) -> Res<Tag> {
    let id = r.u8()?;
    r.string()?;
    network_read(r, id, 0)
}

fn network_count(r: &mut Reader) -> Res<usize> {
    usize::try_from(r.var_i32()?).ok().filter(|&n| n <= r.remaining()).ok_or(Short("nbt length"))
}

fn network_read(r: &mut Reader, id: u8, depth: usize) -> Res<Tag> {
    if depth > MAX_DEPTH {
        return Err(Short("nbt too deep"));
    }
    Ok(match id {
        1 => Tag::Byte(r.u8()? as i8),
        2 => Tag::Short(r.u16_le()? as i16),
        3 => Tag::Int(r.var_i32()?),
        4 => Tag::Long(r.var_i64()?),
        5 => Tag::Float(r.f32_le()?),
        6 => Tag::Double(f64::from_le_bytes(r.bytes(8)?.try_into().map_err(|_| Short("nbt double"))?)),
        7 => {
            let n = network_count(r)?;
            Tag::ByteArray(r.bytes(n)?.to_vec())
        }
        8 => Tag::String(r.string()?),
        9 => {
            let t = r.u8()?;
            let n = network_count(r)?;
            Tag::List((0..n).map(|_| network_read(r, t, depth + 1)).collect::<Res<_>>()?)
        }
        10 => {
            let mut m = BTreeMap::new();
            loop {
                let t = r.u8()?;
                if t == 0 {
                    break;
                }
                let k = r.string()?;
                m.insert(k, network_read(r, t, depth + 1)?);
            }
            Tag::Compound(m)
        }
        11 => {
            let n = network_count(r)?;
            Tag::IntArray((0..n).map(|_| r.var_i32()).collect::<Res<_>>()?)
        }
        12 => {
            let n = network_count(r)?;
            Tag::LongArray((0..n).map(|_| r.var_i64()).collect::<Res<_>>()?)
        }
        _ => return Err(Short("nbt tag type")),
    })
}

/// Writes `tag` as Bedrock's network NBT, as the root with an empty name.
pub fn write_network(w: &mut Writer, tag: &Tag) {
    w.u8(tag.id());
    w.var_u32(0);
    network_payload(w, tag);
}

fn network_string(w: &mut Writer, s: &str) {
    w.var_u32(s.len() as u32);
    w.bytes(s.as_bytes());
}

fn network_payload(w: &mut Writer, tag: &Tag) {
    match tag {
        Tag::Byte(v) => {
            w.u8(*v as u8);
        }
        Tag::Short(v) => {
            w.bytes(&v.to_le_bytes());
        }
        Tag::Int(v) => {
            w.var_i32(*v);
        }
        Tag::Long(v) => {
            w.var_i64(*v);
        }
        Tag::Float(v) => {
            w.bytes(&v.to_le_bytes());
        }
        Tag::Double(v) => {
            w.bytes(&v.to_le_bytes());
        }
        Tag::ByteArray(b) => {
            w.var_i32(b.len() as i32);
            w.bytes(b);
        }
        Tag::String(s) => network_string(w, s),
        Tag::List(l) => {
            w.u8(l.first().map_or(0, Tag::id));
            w.var_i32(l.len() as i32);
            for t in l {
                network_payload(w, t);
            }
        }
        Tag::Compound(m) => {
            for (k, v) in m {
                w.u8(v.id());
                network_string(w, k);
                network_payload(w, v);
            }
            w.u8(0);
        }
        Tag::IntArray(a) => {
            w.var_i32(a.len() as i32);
            for v in a {
                w.var_i32(*v);
            }
        }
        Tag::LongArray(a) => {
            w.var_i32(a.len() as i32);
            for v in a {
                w.var_i64(*v);
            }
        }
    }
}

/// Unzips a gzip member (Geyser ships its palettes gzipped).
pub fn gunzip(data: &[u8]) -> Result<Vec<u8>, &'static str> {
    if data.len() < 18 || data[0] != 0x1f || data[1] != 0x8b || data[2] != 8 {
        return Err("not gzip");
    }
    let flags = data[3];
    let mut at = 10;
    if flags & 4 != 0 {
        let n = u16::from_le_bytes([data[at], data[at + 1]]) as usize;
        at += 2 + n;
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            at += data.get(at..).and_then(|d| d.iter().position(|&b| b == 0)).ok_or("bad gzip")? + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    miniz_oxide::inflate::decompress_to_vec(data.get(at..data.len() - 8).ok_or("bad gzip")?).map_err(|_| "gzip does not inflate")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_compound_is_three_bytes_on_the_network() {
        let mut w = Writer::new();
        write_network(&mut w, &Tag::Compound(BTreeMap::new()));
        assert_eq!(w.buf, [10, 0, 0]);
    }

    #[test]
    fn item_components_read() {
        let raw = gunzip(include_bytes!("../data/item_components.26_60.nbt")).unwrap();
        let root = read_be(&raw).unwrap();
        let Tag::Compound(items) = &root else { panic!() };
        assert!(items.len() > 50, "{} items", items.len());
        assert!(root.get("minecraft:cooked_cod").and_then(|b| b.get("components")).is_some());
    }

    #[test]
    fn the_palettes_read() {
        let raw = gunzip(include_bytes!("../data/block_palette.26_60.nbt")).unwrap();
        let root = read_be(&raw).unwrap();
        let blocks = root.get("blocks").and_then(Tag::as_list).unwrap();
        assert!(blocks.len() > 10_000);
        assert!(blocks.iter().any(|b| b.get("name").and_then(Tag::as_str) == Some("minecraft:grass_block")));
    }
}
