//! 来源8影响/节点目录合法，dyadic值使独立f64参考与GPU点积可逐字节对照。
use super::*;
use crate::production::{
    RenderMeshAnimation, RenderMeshVertex, RenderPrimitiveAnimation, RenderSubmesh,
};
pub(in crate::canvas_wgpu::scene::gpu_tests) type Matrix = [[f64; 4]; 4];
pub(in crate::canvas_wgpu::scene::gpu_tests) const IDENTITY: Matrix = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];
pub(in crate::canvas_wgpu::scene::gpu_tests) fn scene(
    rigid: bool,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let source = Arc::new(xor_asset::ModelDynamicScene {
        import_scale: 1.,
        nodes: (0..8)
            .map(|i| xor_asset::ModelDynamicNode {
                morph_weights: Vec::new(),
                source_index: i,
                // 八关节必须处于同一joint祖先树；独立根会被原严格资产门拒绝。
                parent: (i != 0).then_some(0),
                local: xor_asset::ModelNodeTransform::Matrix(IDENTITY),
            })
            .collect(),
        skins: if rigid {
            vec![]
        } else {
            vec![xor_asset::ModelSkin {
                source_index: 0,
                joints: (0..8).collect(),
                inverse_bind_matrices: vec![IDENTITY; 8],
            }]
        },
        clips: vec![],
    });
    let vertices = [
        [-0.5, -0.5, 0.],
        [0.5, -0.5, 0.],
        [0.5, 0.5, 0.],
        [-0.5, 0.5, 0.],
    ]
    .into_iter()
    .zip([[0., 1.], [1., 1.], [1., 0.], [0., 0.]])
    .map(|(position, uv)| RenderMeshVertex {
        position,
        normal: [0., 0., 1.],
        uv,
        tangent: [1., 0., 0., 1.],
    })
    .collect::<Vec<_>>();
    let animation = Arc::new(RenderMeshAnimation {
        source,
        primitives: vec![RenderPrimitiveAnimation {
            vertex_start: 0,
            vertex_count: 4,
            node: 0,
            morph_targets: Vec::new(),
            skin: (!rigid).then(|| xor_asset::ModelSkinBinding {
                skin: 0,
                vertices: vec![
                    xor_asset::ModelSkinVertex {
                        joints: [0, 1, 2, 3, 4, 5, 6, 7],
                        weights: [0.125; 8]
                    };
                    4
                ],
                joint_bounds: vec![
                    Some(xor_asset::ModelJointBounds {
                        min: [-0.5, -0.5, 0.],
                        max: [0.5, 0.5, 0.]
                    });
                    8
                ],
            }),
        }],
    });
    let mesh = RenderMeshAsset {
        key: "dynamic".into(),
        revision: 1,
        animation: Some(animation),
        vertices: vertices.into(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
        uv1: None,
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            index_start: 0,
            index_count: 6,
            material_slot: 0,
            default_material: None,
            edge_indices: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
        }],
    };
    let mut object = CanvasSceneObject::new("animated", CanvasSceneShape::Plane);
    object.mesh_asset = Some(mesh.key.clone());
    object.cast_shadows = false;
    object.material.use_inline = true;
    object.material.inline_surface.unlit = true;
    object.material.inline_surface.base_color = [0.3, 0.5, 0.8, 1.];
    let camera = CanvasSceneCamera {
        position: [0., 0., 3.],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        rotation_degrees: [0.; 3],
        projection: CanvasProjection::Orthographic {
            vertical_size: 2.,
            near: 0.1,
            far: 10.,
        },
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
    };
    // 两静态真实primitive可合并Count run；动态base独立，不能为Count改节点剔除资格。
    let mut static_mesh = mesh.clone();
    static_mesh.key = "static-count".into();
    static_mesh.animation = None;
    let mut vertices = Vec::new();
    for center in [-1.25, 1.25] {
        for vertex in mesh.vertices.iter() {
            let mut v = *vertex;
            v.position[0] = v.position[0] * 0.5 + center;
            v.position[1] *= 0.5;
            vertices.push(v);
        }
    }
    static_mesh.vertices = vertices.into();
    static_mesh.indices = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7].into();
    let mut second = static_mesh.submeshes[0].clone();
    second.index_start = 6;
    static_mesh.submeshes.push(second);
    let mut static_object = object.clone();
    static_object.id = "static-count".into();
    static_object.mesh_asset = Some(static_mesh.key.clone());
    static_object.position[2] = -1.;
    (
        CanvasSceneSnapshot {
            camera: Some(camera),
            objects: vec![object, static_object],
            ..Default::default()
        },
        RenderAssetSnapshot {
            meshes: vec![mesh, static_mesh],
            ..Default::default()
        },
    )
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    route: u32,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_msaa: samples,
        gpu_visibility: route > 0,
        gpu_spatial_visibility: route == 2,
        gpu_mesh_lod: route == 3,
        gpu_multi_draw: route == 2,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: if scene.lights.is_empty() {
            ShadowQuality::Disabled
        } else {
            ShadowQuality::Low
        },
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    // 夹具必须实际被资产计划接纳，不能靠静态primitive fallback冒充动态GPU。
    for mesh in &assets.meshes {
        mesh.validate()
            .expect("真实动画GPU夹具必须通过完整资产验证");
    }
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn requests(
    scene: &CanvasSceneSnapshot,
) -> Vec<RenderCanvasRequest> {
    vec![RenderCanvasRequest {
        id: "skin-view".into(),
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            object_id: true,
            motion_vectors: true,
        },
        view_camera: Some(RenderViewCamera {
            camera: scene.camera.unwrap(),
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
    }]
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn pose(
    renderer: &mut WgpuCanvasRenderer,
    assets: &RenderAssetSnapshot,
    revision: u64,
    delta: [f64; 2],
    mirror: bool,
) {
    let mesh = &assets.meshes[0];
    let source = &mesh.animation.as_ref().unwrap().source;
    let globals = vec![matrix(delta, mirror); 8];
    // 只有第8关节携带完整8×位移，八项均有正权重；忽略后四影响会明显失败。
    let skin = if source.skins.is_empty() {
        vec![]
    } else {
        let mut banks = vec![IDENTITY; 8];
        banks[7] = matrix([delta[0] * 8., delta[1] * 8.], mirror);
        vec![banks]
    };
    renderer
        .apply_animation_pose_updates(&[CanvasAnimationPoseUpdate {
            object_id: "animated",
            mesh_key: &mesh.key,
            mesh_revision: mesh.revision,
            pose_revision: revision,
            source,
            global_transforms: &globals,
            skin_matrices: &skin,
            morph_weights: &vec![Vec::new(); source.nodes.len()],
        }])
        .unwrap();
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn matrix(delta: [f64; 2], mirror: bool) -> Matrix {
    let mut matrix = IDENTITY;
    matrix[0][0] = if mirror { -1. } else { 1. };
    matrix[3][0] = delta[0];
    matrix[3][1] = delta[1];
    matrix
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn zero_node(
    renderer: &mut WgpuCanvasRenderer,
    assets: &RenderAssetSnapshot,
) {
    let mesh = &assets.meshes[0];
    let source = &mesh.animation.as_ref().unwrap().source;
    let mut collapsed = IDENTITY;
    for (axis, column) in collapsed.iter_mut().enumerate().take(3) {
        column[axis] = 0.;
    }
    collapsed[3][0] = 0.125;
    let globals = vec![collapsed; 8];
    renderer
        .apply_animation_pose_updates(&[CanvasAnimationPoseUpdate {
            object_id: "animated",
            mesh_key: &mesh.key,
            mesh_revision: mesh.revision,
            pose_revision: 2,
            source,
            global_transforms: &globals,
            skin_matrices: &[],
            morph_weights: &vec![Vec::new(); source.nodes.len()],
        }])
        .unwrap();
}
