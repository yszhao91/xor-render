//! 同一资产的表面与真实散边共用VB/IB/作者ID；供CPU和真实GPU复用一份夹具。
use super::*;
use crate::production::{RenderAssetSnapshot, RenderMaterialAsset, RenderMaterialSurface};

pub(in crate::canvas_wgpu::scene) fn scene_assets() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut mesh = super::line_asset();
    mesh.key = "native-mixed-asset".into();
    // 右半前景面Z=1遮挡Z=0散边；左半只有真实散边，两个槽属于同一资产/对象。
    mesh.vertices = [
        [0.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
        [-1.0, -2.8 / 96.0, 0.0],
        [1.0, -2.8 / 96.0, 0.0],
    ]
    .map(|position| RenderMeshVertex {
        position,
        normal: [0.0, 0.0, 1.0],
        uv: [0.0; 2],
        tangent: [1.0, 0.0, 0.0, 1.0],
    })
    .into();
    mesh.indices = vec![0, 1, 2, 0, 2, 3].into();
    let mut native = mesh.submeshes.remove(0);
    native.index_start = 6;
    native.edge_indices = Some(vec![4, 5].into());
    native.material_slot = 1;
    native.default_material = Some("mixed-line-red".into());
    let mut surface = native.clone();
    surface.primitive = RenderPrimitiveBinding::Surface;
    surface.index_start = 0;
    surface.index_count = 6;
    surface.edge_indices = Some(Vec::<u32>::new().into());
    surface.material_slot = 0;
    surface.default_material = Some("mixed-surface-blue".into());
    mesh.submeshes = vec![surface, native];
    let mut object = CanvasSceneObject::new("mixed-source", CanvasSceneShape::Cube);
    object.mesh_asset = Some(mesh.key.clone());
    object.material.slots = vec!["mixed-surface-blue".into(), "mixed-line-red".into()];
    let materials = [
        ("mixed-surface-blue", [0.05, 0.05, 0.7, 1.0]),
        ("mixed-line-red", [0.7, 0.05, 0.05, 1.0]),
    ]
    .map(|(key, base_color)| RenderMaterialAsset {
        named_parameters: Default::default(),
        key: key.into(),
        revision: 1,
        label: key.into(),
        surface: RenderMaterialSurface {
            base_color,
            unlit: true,
            ..Default::default()
        },
        textures: Default::default(),
        program: None,
    })
    .to_vec();
    (
        CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        },
        RenderAssetSnapshot {
            meshes: vec![mesh],
            materials,
            ..Default::default()
        },
    )
}

#[test]
fn native_mixed_asset_validates_surface_triangle_range_and_native_pair_without_extra_faces() {
    let (_, assets) = scene_assets();
    assert_eq!(assets.meshes.len(), 1);
    let mesh = &assets.meshes[0];
    assert_eq!(mesh.validate(), Ok(()));
    assert_eq!((mesh.vertices.len(), mesh.indices.len()), (6, 6));
    assert_eq!(mesh.submeshes.len(), 2);
    let [surface, native] = mesh.submeshes.as_slice() else {
        panic!("一个资产必须同时有两个真实图元槽")
    };
    assert!(surface.primitive.is_surface());
    assert_eq!((surface.index_start, surface.index_count), (0, 6));
    assert!(native.primitive.is_authored_line());
    assert_eq!((native.index_start, native.index_count), (6, 0));
    assert_eq!(native.edge_indices.as_deref(), Some([4, 5].as_slice()));
    let mut reversed = mesh.clone();
    reversed.submeshes.swap(0, 1);
    reversed.submeshes[0].index_start = 0;
    assert_eq!(
        reversed.validate(),
        Ok(()),
        "Native槽可先出现，不占三角bank"
    );
    let mut bad = mesh.clone();
    bad.submeshes[1].index_start = 0;
    assert!(bad.validate().is_err(), "原连续三角区间不能被Native绕过");
    let mut bad = mesh.clone();
    bad.submeshes[1].edge_indices = Some(vec![4, 6].into());
    assert!(bad.validate().is_err(), "Native仍按同一VB真实地址校验");
}

#[test]
fn native_mixed_shared_asset_batches_keep_ranges_materials_and_two_original_entity_ids() {
    let (mut scene, assets) = scene_assets();
    let mut sibling = scene.objects[0].clone();
    sibling.id = "mixed-sibling".into();
    sibling.position[0] = 4.0;
    scene.objects.push(sibling);
    let materials = CompiledMaterialLibrary::compile(&assets);
    assert!(materials.issues().is_empty());
    let meshes = HashMap::from([(assets.meshes[0].key.clone(), assets.meshes[0].clone())]);
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &meshes,
        &materials,
        true,
    );
    assert_eq!(
        (
            mesh.vertices.len(),
            mesh.indices.len(),
            mesh.instances.len()
        ),
        (6, 8, 4)
    );
    assert_eq!(
        mesh.triangle_count(),
        4,
        "两实体各两个真面，Native没有伪三角"
    );
    assert_eq!(mesh.batches.len(), 2);
    assert!(mesh.has_authored_lines && mesh.has_opaque_surfaces);
    let surface = mesh
        .batches
        .iter()
        .find(|b| b.primitive.is_surface())
        .unwrap();
    let native = mesh
        .batches
        .iter()
        .find(|b| b.primitive.is_authored_line())
        .unwrap();
    assert_eq!(
        (surface.indices.clone(), surface.edge_indices.clone()),
        (0..6, 6..6)
    );
    assert_eq!(
        (native.indices.clone(), native.edge_indices.clone()),
        (6..6, 6..8)
    );
    assert_eq!(surface.material.key, "mixed-surface-blue");
    assert_eq!(native.material.key, "mixed-line-red");
    assert!(surface.casts_shadow && !native.casts_shadow);
    assert_eq!(mesh.shadow_casters, 2, "只有每实体的Surface槽是caster");
    let owners = |range: std::ops::Range<u32>| {
        range
            .map(|i| mesh.instance_objects[i as usize].as_deref().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        owners(surface.instances.clone()),
        vec!["mixed-source", "mixed-sibling"]
    );
    assert_eq!(
        owners(native.instances.clone()),
        vec!["mixed-source", "mixed-sibling"]
    );
    let draws = mesh.authored_line_draws().collect::<Vec<_>>();
    assert_eq!(draws.len(), 2);
    for (_, geometry, instances) in draws {
        assert!(geometry.triangles.is_empty());
        assert_eq!(geometry.edges.len(), 2);
        assert_eq!(instances.len(), 1);
        assert_eq!(
            mesh.geometry_pages[geometry.page.0 as usize].indices
                [geometry.edges.start as usize..geometry.edges.end as usize]
                .len(),
            2
        );
    }
}
