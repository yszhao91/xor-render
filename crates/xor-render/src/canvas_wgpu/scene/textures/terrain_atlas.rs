//! 三层atlas的最小驻留合法性来自同作者图；Auto不能把环绕边框裁到不可采样。
use crate::production::{CompiledMaterialLibrary, RenderAssetSnapshot, ResolvedRenderMaterial};
use std::collections::HashMap;
pub(in crate::canvas_wgpu::scene) fn requirements(
    material: &ResolvedRenderMaterial,
) -> Vec<(&str, u32)> {
    let Some(graph) = material.program.as_ref().and_then(|p| p.as_graph()) else {
        return vec![];
    };
    let names = material.textures.texture_name_slots();
    graph
        .instructions()
        .iter()
        .filter_map(|i| {
            if let Some(slot) = i.operation.terrain_texture_slot() {
                names[slot.ordinal() as usize].map(|key| (key, 2))
            } else {
                None
            }
        })
        .collect()
}
pub(in crate::canvas_wgpu::scene::textures) fn minimum_extents(
    assets: &RenderAssetSnapshot,
) -> HashMap<String, u32> {
    let library = CompiledMaterialLibrary::compile(assets);
    let mut minimum = HashMap::<String, u32>::new();
    for (_, material) in library.iter() {
        for (key, size) in requirements(material) {
            minimum
                .entry(key.into())
                .and_modify(|old| *old = (*old).max(size))
                .or_insert(size);
        }
    }
    minimum
}
pub(in crate::canvas_wgpu::scene) fn valid_extent(extent: [u32; 2], minimum: u32) -> bool {
    extent[0] == extent[1] && extent[0].is_power_of_two() && extent[0] >= minimum
}
