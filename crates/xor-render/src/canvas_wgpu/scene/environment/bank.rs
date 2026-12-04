//! 固定黑纹理只首次Queue初始化；后续权威恢复只替换获准参数Buffer。
use super::{allocation, cache::FallbackBank, tickets::BankTickets};
use crate::production::EnvironmentParameters;

pub(super) fn create(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    parameters: EnvironmentParameters,
    tickets: BankTickets,
) -> FallbackBank {
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    let black = allocation::texture(
        device,
        "Xor environment black Cube",
        [1; 2],
        6,
        1,
        usage,
        tickets.black,
    );
    let zero_dfg = allocation::texture(
        device,
        "Xor environment zero DFG",
        [1; 2],
        1,
        1,
        usage,
        tickets.dfg,
    );
    // 真实RGBA16F little-endian，RGB0/alpha1；布局先整体reserve120B。
    let texel = [0_u8, 0, 0, 0, 0, 0, 0, 0x3c];
    let mut cube = [0_u8; 48];
    for pixel in cube.as_chunks_mut::<8>().0 {
        pixel.copy_from_slice(&texel);
    }
    initialize(queue, &black.texture, &cube, 6);
    initialize(queue, &zero_dfg.texture, &texel, 1);
    FallbackBank {
        black,
        zero_dfg,
        params: allocation::params(device, &parameters, tickets.params),
        parameters,
        sampler: allocation::cube_sampler(device),
    }
}

fn initialize(queue: &wgpu::Queue, texture: &wgpu::Texture, bytes: &[u8], layers: u32) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: layers,
        },
    );
}
