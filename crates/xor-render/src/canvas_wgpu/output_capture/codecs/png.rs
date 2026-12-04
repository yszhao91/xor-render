//! W3C PNG第二版：RGBA8+sRGB，filter0与zlib stored blocks；不再执行gamma/tonemap。
use std::io::{self, Write};
pub(in crate::canvas_wgpu::output_capture) fn write_png(
    w: &mut impl Write,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> io::Result<()> {
    if width == 0 || height == 0 || rgba.len() as u64 != u64::from(width) * u64::from(height) * 4 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "PNG实际像素范围不匹配",
        ));
    }
    w.write_all(b"\x89PNG\r\n\x1a\n")?;
    let mut ihdr = [0u8; 13];
    ihdr[..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    chunk(w, b"IHDR", &[&ihdr])?;
    chunk(w, b"sRGB", &[&[0]])?;
    chunk(w, b"IDAT", &[&[0x78, 0x01]])?;
    let mut adler = Adler::default();
    let row = width as usize * 4;
    for y in 0..height as usize {
        // filter单独stored block，随后原行分成最多65535B block；不用创建整幅压缩副本。
        stored(w, false, &[0], &mut adler)?;
        let pixels = &rgba[y * row..(y + 1) * row];
        for (i, part) in pixels.chunks(65535).enumerate() {
            let last = y + 1 == height as usize && (i + 1) * 65535 >= pixels.len();
            stored(w, last, part, &mut adler)?;
        }
    }
    chunk(w, b"IDAT", &[&adler.value().to_be_bytes()])?;
    chunk(w, b"IEND", &[])
}
fn stored(w: &mut impl Write, last: bool, data: &[u8], adler: &mut Adler) -> io::Result<()> {
    let len = data.len() as u16;
    let mut head = [0u8; 5];
    head[0] = u8::from(last);
    head[1..3].copy_from_slice(&len.to_le_bytes());
    head[3..5].copy_from_slice(&(!len).to_le_bytes());
    adler.update(data);
    chunk(w, b"IDAT", &[&head, data])
}
fn chunk(w: &mut impl Write, kind: &[u8; 4], parts: &[&[u8]]) -> io::Result<()> {
    let len: usize = parts.iter().map(|p| p.len()).sum();
    w.write_all(&(len as u32).to_be_bytes())?;
    w.write_all(kind)?;
    let mut crc = crc_update(!0, kind);
    for part in parts {
        w.write_all(part)?;
        crc = crc_update(crc, part);
    }
    w.write_all(&(!crc).to_be_bytes())
}
fn crc_update(mut crc: u32, data: &[u8]) -> u32 {
    for b in data {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320u32.wrapping_mul(crc & 1));
        }
    }
    crc
}
struct Adler {
    a: u32,
    b: u32,
}
impl Default for Adler {
    fn default() -> Self {
        Self { a: 1, b: 0 }
    }
}
impl Adler {
    fn update(&mut self, data: &[u8]) {
        for part in data.chunks(5552) {
            for b in part {
                self.a += u32::from(*b);
                self.b += self.a;
            }
            self.a %= 65521;
            self.b %= 65521;
        }
    }
    fn value(&self) -> u32 {
        (self.b << 16) | self.a
    }
}
