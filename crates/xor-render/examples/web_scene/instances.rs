//! 有限实例化作者场景；网格、裁剪、实例缓冲与绘制全部消费原生产Owner。
use std::sync::OnceLock;
use xor_render::{
    MeshBuilder,
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    production::{
        RenderAssetSnapshot, RenderMaterialAsset, RenderMeshAsset, RenderMeshVertex, RenderSubmesh,
    },
};

pub(super) fn side(name: &str) -> Option<usize> {
    match name {
        "instances-64" => Some(8),
        "instances-1024" => Some(32),
        _ => None,
    }
}

fn mesh() -> RenderMeshAsset {
    static MESH: OnceLock<RenderMeshAsset> = OnceLock::new();
    MESH.get_or_init(|| {
        let (vertices, indices) = MeshBuilder::cube(1.);
        let count = indices.len() as u32;
        RenderMeshAsset {
            key: "instance-cube".into(),
            revision: 1,
            vertices: vertices
                .into_iter()
                .map(|v| RenderMeshVertex {
                    position: v.position,
                    normal: v.normal,
                    uv: v.uv,
                    tangent: v.tangent,
                })
                .collect::<Vec<_>>()
                .into(),
            indices: indices.into(),
            uv1: None,
            animation: None,
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                edge_indices: None,
                index_start: 0,
                index_count: count,
                material_slot: 0,
                uv1_available: false,
                tangent_tex_coord: 0,
                volume_transform: None,
                default_material: None,
            }],
        }
    })
    .clone()
}

pub(super) fn bind(
    side: usize,
    scene: &mut CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
) -> Result<(), String> {
    let environments = assets.environments.clone();
    let mut material = RenderMaterialAsset {
        key: "instance-material".into(),
        revision: 1,
        label: "共享铜色PBR".into(),
        surface: Default::default(),
        textures: Default::default(),
        program: None,
        named_parameters: Default::default(),
    };
    material.surface.base_color = [0.46, 0.19, 0.065, 1.];
    material.surface.metallic = 0.7;
    material.surface.roughness = 0.28;
    *assets = RenderAssetSnapshot {
        environments,
        meshes: vec![mesh()],
        materials: vec![material],
        ..Default::default()
    };
    scene.objects.clear();
    // 1m方块、1.5m中心间距；32行实际占地47.5×47.5m，不把单位方块当城市尺度。
    for row in 0..side {
        for col in 0..side {
            let mut object =
                CanvasSceneObject::new(format!("instance-{row}-{col}"), CanvasSceneShape::Cube);
            object.mesh_asset = Some("instance-cube".into());
            object.position = [
                (col as f32 - (side - 1) as f32 * 0.5) * 1.5,
                0.5,
                (row as f32 - (side - 1) as f32 * 0.5) * 1.5,
            ];
            object.material.use_inline = false;
            object.material.slots = vec!["instance-material".into()];
            scene.objects.push(object);
        }
    }
    xor_render::production::validate_render_scene_assets(scene, assets)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_switch_keeps_geometry_identity_and_shared_material() {
        let mut scene = CanvasSceneSnapshot::default();
        let mut assets = RenderAssetSnapshot::default();
        bind(32, &mut scene, &mut assets).unwrap();
        assert_eq!(scene.objects.len(), 1024);
        assert_eq!(assets.meshes.len(), 1);
        assert_eq!(assets.materials.len(), 1);
        assert!(
            scene
                .objects
                .iter()
                .all(|o| o.mesh_asset.as_deref() == Some("instance-cube")
                    && o.material.slots == ["instance-material"])
        );
        assert_eq!(scene.objects[0].position, [-23.25, 0.5, -23.25]);
        assert_eq!(scene.objects[1023].position, [23.25, 0.5, 23.25]);
        let old = assets.meshes[0].clone();
        bind(8, &mut scene, &mut assets).unwrap();
        assert_eq!(scene.objects.len(), 64);
        assert!(std::sync::Arc::ptr_eq(
            &old.vertices,
            &assets.meshes[0].vertices
        ));
        assert!(std::sync::Arc::ptr_eq(
            &old.indices,
            &assets.meshes[0].indices
        ));
    }
}
