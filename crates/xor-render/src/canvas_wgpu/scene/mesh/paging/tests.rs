//! CPU分页合同验证源拓扑/身份；实际GPU页绑定、图像和全活预算由统一专项验收。
mod contours;
mod dense;
mod exact;
mod measurement;
#[path = "tests/dense/oracle.rs"]
mod oracle;
mod packing;
mod primitive;
mod product;

use super::*;
use crate::canvas_wgpu::scene::materials::MaterialBindingKey;
use crate::canvas_wgpu::scene::mesh::{SceneBatch, SceneInstance, SceneMesh, SceneVertex};
use crate::production::{RenderMaterialSurface, ResolvedRenderMaterial};
use std::ops::Range;

fn vertices(count: u32) -> Vec<SceneVertex> {
    (0..count)
        .map(|i| SceneVertex {
            uv1: [0.0; 2],
            position: [i as f32, -0.0, 0.25],
            normal: [0.0, 1.0, 0.0],
            uv: [i as f32 / 7.0, -0.0],
            color: [i as f32, 0.4, 0.3, 1.0],
            tangent: [1.0, 0.0, 0.0, if i % 2 == 0 { 1.0 } else { -1.0 }],
        })
        .collect()
}

fn batch(indices: Range<u32>, edge_indices: Range<u32>, draw: u32) -> SceneBatch {
    let material = ResolvedRenderMaterial::inline("pages", RenderMaterialSurface::default());
    SceneBatch {
        primitive: Default::default(),
        terrain_patch_bounds: None,
        wind_recipe: None,
        volume_transform: None,
        draw_domain: Default::default(),
        indices,
        edge_indices,
        owner_edge_depth: false,
        instances: draw..draw + 1,
        material_key: MaterialBindingKey::new(&material, true),
        material,
        casts_shadow: true,
        hlod_proxy: false,
        mirrored: false,
        double_sided: false,
        always_shaded: false,
    }
}

fn source(mesh: &SceneMesh, owner: usize, triangles: bool) -> Vec<u32> {
    let span = &mesh.base_fragments[owner];
    mesh.base_bins[span.start as usize..span.end as usize]
        .iter()
        .flat_map(|bin| {
            let page = &mesh.geometry_pages[bin.geometry.page.0 as usize];
            let range = if triangles {
                &bin.geometry.triangles
            } else {
                &bin.geometry.edges
            };
            page.indices[range.start as usize..range.end as usize]
                .iter()
                .map(|&local| page.vertices[local as usize].position[0] as u32)
        })
        .collect()
}

fn fixture(vertices_count: u32, indices: Vec<u32>, batches: Vec<SceneBatch>) -> SceneMesh {
    let instances = batches
        .iter()
        .map(|_| SceneInstance::new(xor_math::Mat4::IDENTITY, [1.0; 4]))
        .collect();
    SceneMesh {
        vertices: vertices(vertices_count),
        indices,
        batches,
        instances,
        ..Default::default()
    }
}
