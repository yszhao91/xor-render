//! OpenEXR单part scanline v2无压缩：HALF/FLOAT/UINT原位模式与字典序channel。
//! 不把线性HDR做SDR gamma，不把整数ID转成float，不伪造线性化Depth。
use crate::canvas_wgpu::output_capture::{channels::CanvasCaptureRequest, layout::CaptureLayout};
use std::io::{self, Write};
#[derive(Clone, Copy)]
struct Channel {
    name: &'static str,
    plane: usize,
    lane: usize,
    size: usize,
    kind: i32,
}
const CHANNELS: [Channel; 10] = [
    Channel {
        name: "A",
        plane: 1,
        lane: 3,
        size: 4,
        kind: 2,
    },
    Channel {
        name: "B",
        plane: 1,
        lane: 2,
        size: 4,
        kind: 2,
    },
    Channel {
        name: "Depth",
        plane: 2,
        lane: 0,
        size: 4,
        kind: 2,
    },
    Channel {
        name: "G",
        plane: 1,
        lane: 1,
        size: 4,
        kind: 2,
    },
    Channel {
        name: "N.X",
        plane: 3,
        lane: 0,
        size: 2,
        kind: 1,
    },
    Channel {
        name: "N.Y",
        plane: 3,
        lane: 1,
        size: 2,
        kind: 1,
    },
    Channel {
        name: "N.Z",
        plane: 3,
        lane: 2,
        size: 2,
        kind: 1,
    },
    Channel {
        name: "ObjectID",
        plane: 4,
        lane: 0,
        size: 4,
        kind: 0,
    },
    Channel {
        name: "R",
        plane: 1,
        lane: 0,
        size: 4,
        kind: 2,
    },
    Channel {
        name: "Roughness",
        plane: 3,
        lane: 3,
        size: 2,
        kind: 1,
    },
];
pub(in crate::canvas_wgpu::output_capture) fn write_exr(
    w: &mut impl Write,
    r: &CanvasCaptureRequest,
    l: &CaptureLayout,
    pixels: &[u8],
    work: &mut [u8],
) -> io::Result<()> {
    let mut header = io::Cursor::new(&mut work[..4096]);
    let selected = r.channels.selected();
    let mut channel_bytes = 0usize;
    for c in CHANNELS.iter().filter(|c| selected[c.plane]) {
        channel_bytes += c.name.len() + 1 + 16;
    }
    header.write_all(&20000630u32.to_le_bytes())?;
    header.write_all(&2u32.to_le_bytes())?;
    prefix(
        &mut header,
        "channels",
        "chlist",
        (channel_bytes + 1) as i32,
    )?;
    for c in CHANNELS.iter().filter(|c| selected[c.plane]) {
        header.write_all(c.name.as_bytes())?;
        header.write_all(&[0])?;
        header.write_all(&c.kind.to_le_bytes())?;
        header.write_all(&[0; 4])?;
        header.write_all(&1i32.to_le_bytes())?;
        header.write_all(&1i32.to_le_bytes())?;
    }
    header.write_all(&[0])?;
    attribute(&mut header, "compression", "compression", &[0])?;
    let mut window = [0u8; 16];
    window[8..12].copy_from_slice(&((r.rect.width - 1) as i32).to_le_bytes());
    window[12..16].copy_from_slice(&((r.rect.height - 1) as i32).to_le_bytes());
    attribute(&mut header, "dataWindow", "box2i", &window)?;
    attribute(&mut header, "displayWindow", "box2i", &window)?;
    attribute(&mut header, "lineOrder", "lineOrder", &[0])?;
    attribute(
        &mut header,
        "pixelAspectRatio",
        "float",
        &1f32.to_le_bytes(),
    )?;
    attribute(&mut header, "screenWindowCenter", "v2f", &[0; 8])?;
    attribute(
        &mut header,
        "screenWindowWidth",
        "float",
        &1f32.to_le_bytes(),
    )?;
    attribute(&mut header,"xorMetadata","string",b"frame.json; FLOAT scene-linear RGB (storage RGB x64 once), unscaled alpha, before exposure/bloom/tone; raw nonlinear depth; UINT source token")?;
    header.write_all(&[0])?;
    let header_len = header.position() as usize;
    w.write_all(&work[..header_len])?;
    let pixel_row = r.rect.width as usize
        * CHANNELS
            .iter()
            .filter(|c| selected[c.plane])
            .map(|c| c.size)
            .sum::<usize>();
    let start = header_len as u64 + u64::from(r.rect.height) * 8;
    for y in 0..r.rect.height {
        w.write_all(&(start + u64::from(y) * (pixel_row as u64 + 8)).to_le_bytes())?;
    }
    let row = &mut work[4096..4096 + pixel_row];
    for y in 0..r.rect.height as usize {
        let mut dst = 0;
        for c in CHANNELS.iter().filter(|c| selected[c.plane]) {
            let p = l.planes[c.plane].expect("已选实际通道");
            let src = p.cpu_offset + y * r.rect.width as usize * p.cpu_bpp as usize;
            for x in 0..r.rect.width as usize {
                let s = src + x * p.cpu_bpp as usize + c.lane * c.size;
                row[dst..dst + c.size].copy_from_slice(&pixels[s..s + c.size]);
                dst += c.size;
            }
        }
        w.write_all(&(y as i32).to_le_bytes())?;
        w.write_all(&(pixel_row as i32).to_le_bytes())?;
        w.write_all(row)?;
    }
    Ok(())
}
fn prefix(w: &mut impl Write, name: &str, kind: &str, size: i32) -> io::Result<()> {
    w.write_all(name.as_bytes())?;
    w.write_all(&[0])?;
    w.write_all(kind.as_bytes())?;
    w.write_all(&[0])?;
    w.write_all(&size.to_le_bytes())
}
fn attribute(w: &mut impl Write, name: &str, kind: &str, value: &[u8]) -> io::Result<()> {
    prefix(w, name, kind, value.len() as i32)?;
    w.write_all(value)
}
