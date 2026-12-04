//! CPU合同沿原冷装配生成真实batch；没有Device、伪静态bool或新数值内核。
use super::{FULL, from_batch};
use crate::{
    canvas_scene::{CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    canvas_wgpu::scene::{
        mesh::{PrimitiveMeshes, SceneMesh, build_scene},
        pipeline::raster::primitive,
    },
    production::{
        CompiledMaterialLibrary, RenderMeshAnimation, RenderMeshAsset, RenderMeshVertex,
        RenderPrimitiveAnimation, RenderSubmesh,
    },
};
use std::{collections::HashMap, sync::Arc};

fn build(
    objects: Vec<CanvasSceneObject>,
    meshes: HashMap<String, RenderMeshAsset>,
    storage: bool,
) -> SceneMesh {
    build_scene(
        &CanvasSceneSnapshot {
            objects,
            ..Default::default()
        },
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &meshes,
        &CompiledMaterialLibrary::default(),
        storage,
    )
}

#[test]
fn original_static_batches_preserve_all_four_cull_handedness_slots() {
    // 预期值手列，不调用候选生成golden；双面两槽的front_face不同而cull同为None。
    let cases = [
        (
            false,
            false,
            0b0001,
            wgpu::FrontFace::Ccw,
            Some(wgpu::Face::Back),
        ),
        (
            false,
            true,
            0b0010,
            wgpu::FrontFace::Cw,
            Some(wgpu::Face::Back),
        ),
        (true, false, 0b0100, wgpu::FrontFace::Ccw, None),
        (true, true, 0b1000, wgpu::FrontFace::Cw, None),
    ];
    for storage in [false, true] {
        let mut union = 0;
        for (double_sided, mirrored, expected, front, cull) in cases {
            let mut object = CanvasSceneObject::new("static", CanvasSceneShape::Cube);
            object.material.use_inline = true;
            object.material.inline_surface.double_sided = double_sided;
            object.scale = if mirrored { [-1.0, 1.0, 1.0] } else { [1.0; 3] };
            let mesh = build(vec![object], HashMap::new(), storage);
            assert_eq!(mesh.batches.len(), 1);
            assert!(mesh.skinning.actors.is_empty());
            let batch = &mesh.batches[0];
            assert!(!batch.indices.is_empty());
            assert_eq!(
                (batch.double_sided, batch.mirrored),
                (double_sided, mirrored)
            );
            for slot in batch.instances.clone() {
                assert_eq!(mesh.instances[slot as usize].mirrored(), mirrored);
            }
            let mask = from_batch(Some(&mesh), 0);
            assert_eq!(mask, expected);
            assert_eq!(mask.count_ones(), 1);
            let actual = primitive(batch.double_sided, batch.mirrored);
            assert_eq!(actual.front_face, front);
            assert_eq!(actual.cull_mode, cull);
            union |= mask;
        }
        assert_eq!(union, FULL);
        // 只是原四槽对应的单位换算，不是新增预算Owner或GPU创建量实测。
        assert_eq!(union.count_ones(), 4);
        assert_eq!(union.count_ones() * 2, 8);
    }
}

#[test]
fn unknown_future_or_missing_batch_never_claims_one_static_slot() {
    assert_eq!(from_batch(None, 0), FULL);
    assert_eq!(from_batch(Some(&SceneMesh::default()), 0), FULL);
    let mesh = build(
        vec![CanvasSceneObject::new("known", CanvasSceneShape::Cube)],
        HashMap::new(),
        true,
    );
    assert_eq!(from_batch(Some(&mesh), mesh.batches.len()), FULL);
    assert_eq!(from_batch(Some(&mesh), usize::MAX), FULL);
}

fn dynamic_asset(skinned: bool) -> RenderMeshAsset {
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let source = Arc::new(xor_asset::ModelDynamicScene {
        import_scale: 1.0,
        nodes: vec![xor_asset::ModelDynamicNode {
            source_index: 0,
            parent: None,
            local: xor_asset::ModelNodeTransform::Matrix(identity),
            morph_weights: Vec::new(),
        }],
        skins: if skinned {
            vec![xor_asset::ModelSkin {
                source_index: 0,
                joints: vec![0],
                inverse_bind_matrices: vec![identity],
            }]
        } else {
            Vec::new()
        },
        clips: Vec::new(),
    });
    let vertices = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
        .into_iter()
        .map(|position| RenderMeshVertex {
            position,
            normal: [0.0, 0.0, 1.0],
            uv: [position[0], position[1]],
            tangent: [1.0, 0.0, 0.0, 1.0],
        })
        .collect::<Vec<_>>();
    let indices = vec![0, 1, 2];
    let submeshes = vec![RenderSubmesh {
        primitive: Default::default(),
        index_start: 0,
        index_count: 3,
        material_slot: 0,
        default_material: None,
        edge_indices: None,
        uv1_available: false,
        tangent_tex_coord: 0,
        volume_transform: None,
    }];
    let animation = Arc::new(RenderMeshAnimation {
        source,
        primitives: vec![RenderPrimitiveAnimation {
            vertex_start: 0,
            vertex_count: 3,
            node: 0,
            morph_targets: Vec::new(),
            skin: skinned.then(|| xor_asset::ModelSkinBinding {
                skin: 0,
                vertices: vec![
                    xor_asset::ModelSkinVertex {
                        joints: [0; 8],
                        weights: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    };
                    3
                ],
                joint_bounds: vec![Some(xor_asset::ModelJointBounds {
                    min: [0.0; 3],
                    max: [1.0, 1.0, 0.0],
                })],
            }),
        }],
    });
    animation.validate(&vertices, &indices, &submeshes).unwrap();
    RenderMeshAsset {
        key: "dynamic-mask".into(),
        revision: 1,
        vertices: vertices.into(),
        indices: indices.into(),
        submeshes,
        uv1: None,
        animation: Some(animation),
    }
}

#[test]
fn original_rigid_and_skinned_actors_conservatively_require_whole_family() {
    for skinned in [false, true] {
        let asset = dynamic_asset(skinned);
        let mut object = CanvasSceneObject::new("animated", CanvasSceneShape::Plane);
        object.mesh_asset = Some(asset.key.clone());
        let mesh = build(
            vec![
                object,
                CanvasSceneObject::new("static", CanvasSceneShape::Cube),
            ],
            HashMap::from([(asset.key.clone(), asset)]),
            true,
        );
        assert_eq!(mesh.skinning.actors.len(), 1);
        assert!(mesh.batches.len() >= 2);
        assert!(
            mesh.batches
                .iter()
                .enumerate()
                .any(|(i, _)| !mesh.skinning.is_dynamic_batch(i))
        );
        for index in 0..mesh.batches.len() {
            assert_eq!(from_batch(Some(&mesh), index), FULL);
        }
    }
}
