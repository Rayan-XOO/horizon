//! Byte readers and writers in the encodings RakNet and the Bedrock protocol mix: big-endian for
//! RakNet, little-endian and LEB128 var-ints for Bedrock packets.

/// Reading ran past the end of the buffer or met a value out of range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Short(pub &'static str);

impl std::fmt::Display for Short {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "malformed packet: {}", self.0)
    }
}

impl std::error::Error for Short {}

pub type Res<T> = Result<T, Short>;

pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    pub fn rest(&mut self) -> &'a [u8] {
        let r = &self.buf[self.pos..];
        self.pos = self.buf.len();
        r
    }

    pub fn bytes(&mut self, n: usize) -> Res<&'a [u8]> {
        if self.remaining() < n {
            return Err(Short("truncated"));
        }
        let r = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(r)
    }

    pub fn skip(&mut self, n: usize) -> Res<()> {
        self.bytes(n).map(|_| ())
    }

    pub fn u8(&mut self) -> Res<u8> {
        Ok(self.bytes(1)?[0])
    }

    pub fn bool(&mut self) -> Res<bool> {
        Ok(self.u8()? != 0)
    }

    pub fn u16_be(&mut self) -> Res<u16> {
        Ok(u16::from_be_bytes(self.bytes(2)?.try_into().unwrap()))
    }

    pub fn u16_le(&mut self) -> Res<u16> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }

    pub fn u24_le(&mut self) -> Res<u32> {
        let b = self.bytes(3)?;
        Ok(u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16)
    }

    pub fn u32_be(&mut self) -> Res<u32> {
        Ok(u32::from_be_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn i32_be(&mut self) -> Res<i32> {
        Ok(i32::from_be_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn u32_le(&mut self) -> Res<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn i64_be(&mut self) -> Res<i64> {
        Ok(i64::from_be_bytes(self.bytes(8)?.try_into().unwrap()))
    }

    pub fn var_u32(&mut self) -> Res<u32> {
        let mut v: u32 = 0;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            v |= u32::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(Short("var-int too long"))
    }

    pub fn var_i32(&mut self) -> Res<i32> {
        let v = self.var_u32()?;
        Ok((v >> 1) as i32 ^ -((v & 1) as i32))
    }

    pub fn f32_le(&mut self) -> Res<f32> {
        Ok(f32::from_bits(self.u32_le()?))
    }

    pub fn var_u64(&mut self) -> Res<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let b = self.u8()?;
            v |= u64::from(b & 0x7f) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(Short("var-long too long"))
    }

    pub fn var_i64(&mut self) -> Res<i64> {
        let v = self.var_u64()?;
        Ok((v >> 1) as i64 ^ -((v & 1) as i64))
    }

    /// A var-int length, then that many bytes.
    pub fn var_bytes(&mut self) -> Res<&'a [u8]> {
        let n = self.var_u32()? as usize;
        self.bytes(n)
    }

    pub fn string(&mut self) -> Res<String> {
        String::from_utf8(self.var_bytes()?.to_vec()).map_err(|_| Short("string is not UTF-8"))
    }

    /// A little-endian `u32` length, then that many bytes of UTF-8 (the login's two JWT strings).
    pub fn le_string(&mut self, max: usize) -> Res<String> {
        let n = self.u32_le()? as usize;
        if n > max {
            return Err(Short("string too long"));
        }
        String::from_utf8(self.bytes(n)?.to_vec()).map_err(|_| Short("string is not UTF-8"))
    }
}

#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(first: u8) -> Self {
        Self { buf: vec![first] }
    }

    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.buf.push(v);
        self
    }

    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.u8(u8::from(v))
    }

    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.buf.extend_from_slice(v);
        self
    }

    pub fn u16_be(&mut self, v: u16) -> &mut Self {
        self.bytes(&v.to_be_bytes())
    }

    pub fn u16_le(&mut self, v: u16) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }

    pub fn u24_le(&mut self, v: u32) -> &mut Self {
        self.bytes(&v.to_le_bytes()[..3])
    }

    pub fn u32_be(&mut self, v: u32) -> &mut Self {
        self.bytes(&v.to_be_bytes())
    }

    pub fn i32_be(&mut self, v: i32) -> &mut Self {
        self.bytes(&v.to_be_bytes())
    }

    pub fn u32_le(&mut self, v: u32) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }

    pub fn i64_be(&mut self, v: i64) -> &mut Self {
        self.bytes(&v.to_be_bytes())
    }

    pub fn i64_le(&mut self, v: i64) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }

    pub fn f32_le(&mut self, v: f32) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }

    pub fn var_u32(&mut self, mut v: u32) -> &mut Self {
        loop {
            if v < 0x80 {
                return self.u8(v as u8);
            }
            self.u8((v as u8 & 0x7f) | 0x80);
            v >>= 7;
        }
    }

    pub fn var_u64(&mut self, mut v: u64) -> &mut Self {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.buf.push(b);
                return self;
            }
            self.buf.push(b | 0x80);
        }
    }

    /// Zig-zag var-long.
    pub fn var_i64(&mut self, v: i64) -> &mut Self {
        self.var_u64(((v << 1) ^ (v >> 63)) as u64)
    }

    pub fn var_i32(&mut self, v: i32) -> &mut Self {
        self.var_u32(((v << 1) ^ (v >> 31)) as u32)
    }

    pub fn var_bytes(&mut self, v: &[u8]) -> &mut Self {
        self.var_u32(v.len() as u32).bytes(v)
    }

    pub fn string(&mut self, v: &str) -> &mut Self {
        self.var_bytes(v.as_bytes())
    }

    pub fn le_string(&mut self, v: &str) -> &mut Self {
        self.u32_le(v.len() as u32).bytes(v.as_bytes())
    }

    /// A UUID as Bedrock writes it: the most significant half, then the least, each little-endian.
    pub fn uuid(&mut self, v: u128) -> &mut Self {
        self.i64_le((v >> 64) as i64).i64_le(v as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn var_ints_round_trip() {
        for v in [0, 1, 127, 128, 300, 16384, u32::MAX] {
            let mut w = Writer::new();
            w.var_u32(v);
            assert_eq!(Reader::new(&w.buf).var_u32(), Ok(v));
        }
        for v in [0, -1, 1, -64, 64, i32::MIN, i32::MAX] {
            let mut w = Writer::new();
            w.var_i32(v);
            assert_eq!(Reader::new(&w.buf).var_i32(), Ok(v));
        }
    }

    #[test]
    fn zigzag_matches_bedrock() {
        let mut w = Writer::new();
        w.var_i32(-1).var_i32(1);
        assert_eq!(w.buf, [1, 2]);
    }

    #[test]
    fn u24_is_little_endian() {
        let mut w = Writer::new();
        w.u24_le(0x0a0b0c);
        assert_eq!(w.buf, [0x0c, 0x0b, 0x0a]);
        assert_eq!(Reader::new(&w.buf).u24_le(), Ok(0x0a0b0c));
    }
}
