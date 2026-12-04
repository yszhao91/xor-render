//! 作者链独立生成：POT、NPOT和短轴1，每槽尺寸/first/颜色空间各不相同。
use super::*;

pub(super) fn input(case: usize) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::tangent_probe::fixture([1.0; 3], false, true, 1.0);
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.objects[0].cast_shadows = true;
    let uv_scale = [0.11, 1.37, 0.23][case];
    let vertices = assets.meshes[0]
        .vertices
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, mut vertex)| {
            let [u, v] = [[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]][index];
            vertex.uv = [
                (u * 1.83 + v * 0.37) * uv_scale,
                (v * 0.83 + u * 0.13) * uv_scale,
            ];
            vertex
        })
        .collect::<Vec<_>>();
    assets.meshes[0].vertices = vertices.into();
    let dimensions = match case {
        0 => [[512, 256], [256, 128], [1024, 64], [64, 32], [256, 512]],
        1 => [[509, 257], [255, 129], [1021, 65], [63, 31], [257, 509]],
        _ => [[1, 509], [255, 1], [1, 1021], [1, 63], [509, 1]],
    };
    assets.textures = dimensions
        .into_iter()
        .enumerate()
        .map(|(slot, extent)| texture(slot, extent, 1))
        .collect();
    let names = assets
        .textures
        .iter()
        .map(|asset| Some(asset.key.clone()))
        .collect::<Vec<_>>();
    let material = &mut scene.objects[0].material;
    material.inline_textures = crate::production::RenderMaterialTextures {
        anisotropy: None,
        sheen: None,
        transmission: None,
        volume: None,
        specular: None,

        coordinates: Default::default(),
        samplers: Default::default(),
        base_color: names[0].clone(),
        normal: names[1].clone(),
        metallic_roughness: names[2].clone(),
        occlusion: names[3].clone(),
        emissive: names[4].clone(),
        clearcoat: None,
    };
    material.inline_surface.base_color = [0.8, 0.7, 0.6, 1.0];
    material.inline_surface.emissive_color = [0.3, 0.2, 0.4];
    material.inline_surface.emissive_strength = 0.5;
    material.inline_surface.metallic = 0.4;
    material.inline_surface.roughness = 0.7;
    let mut light = CanvasSceneLight::new("e52-direction", CanvasLightKind::Directional);
    light.direction = [0.0, 0.0, -1.0];
    light.intensity = 1200.0;
    scene.lights = vec![light];
    (scene, assets)
}

fn texture(slot: usize, extent: [u32; 2], revision: u64) -> RenderTextureAsset {
    let levels = u32::BITS - extent[0].max(extent[1]).leading_zeros();
    let mips = (0..levels)
        .map(|level| {
            let width = (extent[0] >> level).max(1);
            let height = (extent[1] >> level).max(1);
            let mut bytes = Vec::with_capacity((width * height * 4) as usize);
            for y in 0..height {
                for x in 0..width {
                    let q = ((x * 17 + y * 23 + level * 31) % 79) as u8;
                    let color = match slot {
                        0 => [
                            80 + q,
                            140 - q / 2,
                            60 + q / 3,
                            if (x + y) % 3 == 0 { 80 } else { 255 },
                        ],
                        1 => [125 + q / 3, 140 + q / 2, 220 + q / 3, 255],
                        2 => [255, 110 + q, 50 + q / 2, 255],
                        3 => [150 + q, 255, 255, 255],
                        _ => [30 + q / 2, 20 + q / 3, 40 + q / 4, 255],
                    };
                    bytes.extend_from_slice(&color);
                }
            }
            RenderTextureMip {
                width,
                height,
                rgba8: bytes.into(),
            }
        })
        .collect();
    RenderTextureAsset {
        cooked_bc7: None,
        mip_provenance: None,
        key: format!("e52-slot-{slot}"),
        revision,
        srgb: slot == 0 || slot == 4,
        mips,
    }
}
