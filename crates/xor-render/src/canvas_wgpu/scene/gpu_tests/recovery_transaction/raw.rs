//! 真正Copy回读生产Storage与材质表；Attributes由完整生产HDR与fresh验证。
use super::*;

pub(super) fn tables(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<Vec<u32>> {
    let mut buffers = Vec::new();
    if let Some(tables) = renderer.scene.instance_buffers.storage_buffers() {
        buffers.extend(tables);
    }
    if let Some(material) = renderer.scene.instance_buffers.material_buffer() {
        buffers.push(material);
    }
    if let Some(bounds) = renderer.scene.instance_buffers.bounds_buffer() {
        buffers.push(bounds);
    }
    buffers
        .into_iter()
        .map(|buffer| {
            super::super::visibility::read_buffer(device, queue, buffer, 0, buffer.size())
        })
        .collect()
}

pub(super) fn normalize_scope(tables: &mut [Vec<u32>]) {
    // references与metadata仅scope不同；其余矩阵、材质、代次/alive/交互位逐字相等。
    for row in tables[2].as_chunks_mut::<4>().0 {
        if row[2] != 0 {
            row[2] = 1;
        }
    }
    for row in tables[3].as_chunks_mut::<8>().0 {
        if row[2] != 0 {
            row[2] = 1;
        }
    }
}

pub(super) fn asset(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: &RenderAssetSnapshot,
    label: &str,
) {
    let owner = super::super::resident_texture::support::owner(renderer, "paint");
    super::super::resident_texture::raw::assert_asset(
        &owner,
        &source.textures[0],
        device,
        queue,
        label,
    );
}
