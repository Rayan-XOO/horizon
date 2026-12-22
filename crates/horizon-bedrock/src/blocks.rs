//! The Java block states of the chunks the player has loaded, packed: the bridge needs the block
//! a fake container replaced to put it back (as Geyser's world cache does).

use std::collections::HashMap;

/// One section's 4096 states (Bedrock's x, z, y order, as java.rs gives them): a palette and
/// each block's index into it, `bits` wide.
struct Packed {
    palette: Vec<u32>,
    bits: u32,
    words: Vec<u64>,
}

impl Packed {
    /// None for a section of air only.
    fn new(states: &[u32; 4096]) -> Option<Packed> {
        let mut palette: Vec<u32> = Vec::new();
        let mut index: HashMap<u32, u32> = HashMap::new();
        let ids: Vec<u32> = states
            .iter()
            .map(|&s| {
                *index.entry(s).or_insert_with(|| {
                    palette.push(s);
                    palette.len() as u32 - 1
                })
            })
            .collect();
        if palette == [0] {
            return None;
        }
        let bits = (32 - (palette.len() as u32 - 1).leading_zeros()).max(1);
        let per = 64 / bits;
        let mut words = vec![0u64; 4096_usize.div_ceil(per as usize)];
        for (i, id) in ids.into_iter().enumerate() {
            let (w, at) = (i / per as usize, (i as u32 % per) * bits);
            words[w] |= u64::from(id) << at;
        }
        Some(Packed { palette, bits, words })
    }

    fn get(&self, i: usize) -> u32 {
        let per = (64 / self.bits) as usize;
        let id = (self.words[i / per] >> ((i % per) as u32 * self.bits)) & ((1 << self.bits) - 1);
        self.palette.get(id as usize).copied().unwrap_or(0)
    }

    fn unpack(&self) -> Box<[u32; 4096]> {
        let mut out = Box::new([0u32; 4096]);
        for (i, s) in out.iter_mut().enumerate() {
            *s = self.get(i);
        }
        out
    }
}

/// The loaded chunks' blocks, by chunk.
#[derive(Default)]
pub struct Cache {
    /// The dimension's lowest section (in sections).
    base: i32,
    chunks: HashMap<(i32, i32), Vec<Option<Packed>>>,
}

/// How far (in chunks) from the player's centre chunks stay kept.
const KEEP: i32 = 16;

fn locate(pos: [i32; 3]) -> ((i32, i32), i32, usize) {
    let (lx, lz, ly) = (pos[0].rem_euclid(16) as usize, pos[2].rem_euclid(16) as usize, pos[1].rem_euclid(16) as usize);
    ((pos[0].div_euclid(16), pos[2].div_euclid(16)), pos[1].div_euclid(16), (lx << 8) | (lz << 4) | ly)
}

impl Cache {
    /// A chunk as java.rs gives it: sections bottom up from `base`.
    pub fn put(&mut self, base: i32, x: i32, z: i32, blocks: &[Box<[u32; 4096]>]) {
        if base != self.base {
            self.chunks.clear();
            self.base = base;
        }
        self.chunks.insert((x, z), blocks.iter().map(|s| Packed::new(s)).collect());
    }

    /// Forgets the chunks far from the player's centre chunk.
    pub fn keep_near(&mut self, centre: [i32; 2]) {
        self.chunks.retain(|&(x, z), _| (x - centre[0]).abs() <= KEEP && (z - centre[1]).abs() <= KEEP);
    }

    pub fn clear(&mut self) {
        self.chunks.clear();
    }

    /// The Java state at `pos`; None where the bridge has no chunk.
    pub fn get(&self, pos: [i32; 3]) -> Option<u32> {
        let (chunk, section, i) = locate(pos);
        let sections = self.chunks.get(&chunk)?;
        let s = usize::try_from(section - self.base).ok()?;
        Some(sections.get(s)?.as_ref().map_or(0, |p| p.get(i)))
    }

    /// A block update.
    pub fn set(&mut self, pos: [i32; 3], state: u32) {
        let (chunk, section, i) = locate(pos);
        let Some(sections) = self.chunks.get_mut(&chunk) else { return };
        let Some(slot) = usize::try_from(section - self.base).ok().and_then(|s| sections.get_mut(s)) else { return };
        let mut states = slot.as_ref().map_or_else(|| Box::new([0u32; 4096]), Packed::unpack);
        states[i] = state;
        *slot = Packed::new(&states);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_kept_and_updated() {
        let mut section = Box::new([0u32; 4096]);
        for (i, s) in section.iter_mut().enumerate() {
            *s = (i % 37) as u32;
        }
        let mut c = Cache::default();
        c.put(-4, -1, 2, &[Box::new([0; 4096]), section.clone()]);
        // section 1 from base -4: y -48..-33; x -16..-1, z 32..47
        let pos = |i: usize| [-16 + (i >> 8) as i32, -48 + (i & 15) as i32, 32 + ((i >> 4) & 15) as i32];
        for i in [0, 1, 300, 4095] {
            assert_eq!(c.get(pos(i)), Some((i % 37) as u32), "block {i}");
        }
        assert_eq!(c.get([-16, -64, 32]), Some(0), "air section");
        assert_eq!(c.get([0, -48, 32]), None, "another chunk");
        c.set(pos(5), 1000);
        assert_eq!(c.get(pos(5)), Some(1000));
        assert_eq!(c.get(pos(6)), Some(6));
        c.set([-16, -64, 32], 7);
        assert_eq!(c.get([-16, -64, 32]), Some(7));
        c.keep_near([40, 40]);
        assert_eq!(c.get(pos(0)), None);
    }
}
