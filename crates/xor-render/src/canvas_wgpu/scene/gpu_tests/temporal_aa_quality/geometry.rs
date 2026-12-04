//! 同生产网格/纹理/材质；高分辨率参考不会复制TAA重投影或历史算法。
use super::*;

fn mesh(key: &str, rectangles: &[[f32; 4]]) -> RenderMeshAsset {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for [left, right, bottom, top] in rectangles {
        let first = vertices.len() as u32;
        vertices.extend(
            [
                [*left, *bottom, 0.0],
                [*right, *bottom, 0.0],
                [*right, *top, 0.0],
                [*left, *top, 0.0],
            ]
            .into_iter()
            .zip([[0., 1.], [1., 1.], [1., 0.], [0., 0.]])
            .map(|(position, uv)| RenderMeshVertex {
                position,
                uv,
                normal: [0., 0., 1.],
                tangent: [1., 0., 0., 1.],
            }),
        );
        indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    let count = indices.len() as u32;
    RenderMeshAsset {
        animation: None,
        key: key.into(),
        revision: 1,
        uv1: None,
        vertices: vertices.into(),
        indices: indices.into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            index_start: 0,
            index_count: count,
            material_slot: 0,
            default_material: None,
            edge_indices: Some(Arc::from([])),
            uv1_available: false,
            tangent_tex_coord: 0,
        }],
    }
}
fn object(id: &str, key: &str, layer: u32, color: [f32; 4], z: f32) -> CanvasSceneObject {
    let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
    object.layers = CanvasLayerMask::from_bits(layer);
    object.mesh_asset = Some(key.into());
    object.position[2] = z;
    object.cast_shadows = false;
    object.material.inline_surface = RenderMaterialSurface {
        base_color: color,
        unlit: true,
        double_sided: true,
        ..Default::default()
    };
    object
}
pub(super) fn data(blend: bool) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let bars: Vec<_> = (0..13)
        .map(|i| {
            let x = -0.91 + i as f32 * 0.15;
            [x, x + 0.0325, -0.91, 0.91]
        })
        .collect();
    let mut assets = RenderAssetSnapshot {
        meshes: vec![
            mesh("thin-bars", &bars),
            mesh("quad", &[[-1., 1., -1., 1.]]),
        ],
        ..Default::default()
    };
    let checker: Vec<_> = (0..32)
        .flat_map(|y| {
            (0..32).flat_map(move |x| {
                let value = if (x + y) % 2 == 0 { 28 } else { 230 };
                [value, value, value, 255]
            })
        })
        .collect();
    assets.textures.push(RenderTextureAsset {
        key: "checker".into(),
        revision: 1,
        srgb: false,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![RenderTextureMip {
            width: 32,
            height: 32,
            rgba8: checker.into(),
        }],
    });
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    for (layer, color) in [(1, [1., 0.2, 0.1, 1.]), (2, [0.1, 0.3, 1., 1.])] {
        let mut background = object(&format!("background-{layer}"), "quad", layer, color, -0.2);
        background.material.inline_textures.base_color = Some("checker".into());
        background.material.inline_textures.samplers = MaterialTextureSamplers {
            base_color: Some(TextureSamplerDescriptor {
                mag_filter: TextureMagFilter::Nearest,
                min_filter: TextureMinFilter::Nearest,
                ..Default::default()
            }),
            ..Default::default()
        };
        scene.objects.push(background);
        scene.objects.push(object(
            &format!("bars-{layer}"),
            "thin-bars",
            layer,
            color,
            0.0,
        ));
        if blend {
            let mut foreground = object(
                &format!("blend-{layer}"),
                "quad",
                layer,
                [0.3, 0.9, 0.2, 0.5],
                0.2,
            );
            foreground.scale = [0.273, 0.637, 1.];
            foreground.position[0] = 0.021;
            foreground.rotation_degrees[2] = 17.0;
            foreground.material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
            scene.objects.push(foreground);
        }
    }
    (scene, assets)
}
