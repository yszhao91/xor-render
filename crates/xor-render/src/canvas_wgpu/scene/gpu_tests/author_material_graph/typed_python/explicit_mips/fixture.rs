//! 原始mip作者夹具；每级独立标记及角点，oracle不调用材质编译器求值。
use super::*;
use crate::production::{
    MaterialTextureResidencyPolicy, RenderMaterialSurface, RenderTextureAsset, RenderTextureMip,
};
use xor_asset::{TextureMagFilter, TextureMinFilter, TextureSamplerDescriptor};
pub(super) const SHAPES: [(u32, u32, usize); 3] = [(8, 4, 4), (7, 5, 3), (5, 3, 2)];
pub(super) const COLORS: [[u8; 4]; 4] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 255, 255],
];
pub(super) fn texture(index: usize) -> RenderTextureAsset {
    let (w, h, count) = SHAPES[index];
    RenderTextureAsset {
        key: format!("mip-source-{index}"),
        revision: 1,
        srgb: false,
        mip_provenance: None,
        cooked_bc7: None,
        mips: (0..count)
            .map(|level| {
                let width = (w >> level).max(1);
                let height = (h >> level).max(1);
                let mut pixels = vec![COLORS[level]; (width * height) as usize];
                if width * height > 1 {
                    pixels[(width * height - 1) as usize] = [255; 4];
                }
                if width >= 3 {
                    pixels[(width - 2) as usize] = [255, 255, 0, 255];
                }
                RenderTextureMip {
                    width,
                    height,
                    rgba8: pixels.into_iter().flatten().collect::<Vec<_>>().into(),
                }
            })
            .collect(),
    }
}
pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, _, mut assets) = super::super::super::fixture::sources(0.25, [1.0; 3]);
    scene.objects.truncate(1);
    scene.objects[0].position = [0.0; 3];
    scene.objects[0].scale = [0.65; 3];
    assets.textures.clear();
    assets.normal_statistics.clear();
    assets.materials.clear();
    assets.material_instances.clear();
    (scene, assets)
}
pub(super) fn add_material(
    assets: &mut RenderAssetSnapshot,
    key: &str,
    texture: usize,
    source: &str,
) {
    let mut material = support::material(
        key,
        RenderMaterialSurface {
            emissive_strength: 1.0,
            ..Default::default()
        },
        RenderMaterialTextures {
            base_color: Some(format!("mip-source-{texture}")),
            ..Default::default()
        },
        support::compiled(source),
    );
    material.textures.samplers.base_color = Some(TextureSamplerDescriptor {
        mag_filter: TextureMagFilter::Nearest,
        min_filter: TextureMinFilter::NearestMipmapLinear,
        ..Default::default()
    });
    assets.materials.push(material);
}
pub(super) fn oracle(object: &mut CanvasSceneObject, color: [f32; 3], roughness: f32) {
    object.material = Default::default();
    object.material.inline_surface = RenderMaterialSurface {
        emissive_color: color,
        emissive_strength: 1.0,
        roughness,
        ..Default::default()
    };
}
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    policy: MaterialTextureResidencyPolicy,
) -> WgpuCanvasRenderer {
    let mut renderer = super::super::super::fixture::renderer(
        context,
        0,
        SceneMsaaMode::Disabled,
        256,
        scene,
        assets,
    );
    renderer.set_material_texture_residency(policy).unwrap();
    renderer
}
pub(super) fn optional_first(renderer: &WgpuCanvasRenderer, key: &str) -> Option<u32> {
    renderer
        .scene
        .materials
        .as_ref()?
        .texture_graph_layout()
        .iter()
        .find(|entry| entry.key == key)
        .map(|entry| entry.first_source_mip)
}
pub(super) fn first(renderer: &WgpuCanvasRenderer, key: &str) -> u32 {
    optional_first(renderer, key).expect("本阶段必须存在已实际安装的作者source tail")
}
