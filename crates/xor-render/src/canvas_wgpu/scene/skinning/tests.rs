//! 真实8影响输入的独立f64边界、负/零尺度与实际WGSL ABI/设备准入合同。
use super::*;
use std::sync::Arc;
use wgpu::naga;
#[test]
fn e79_skinning_abi_limits_shader_and_conservative_eight_influence_math() {
    assert_eq!(std::mem::size_of::<abi::InfluenceRow>(), 64);
    assert_eq!(std::mem::size_of::<abi::DispatchParams>(), 16);
    assert_eq!(std::mem::size_of::<super::super::mesh::SceneVertex>(), 72);
    let row = xor_asset::ModelSkinVertex {
        joints: [0, 1, 2, 3, 4, 5, 6, 7],
        weights: [0.125; 8],
    };
    let packed = abi::InfluenceRow::new(37, 2, row);
    assert_eq!(
        packed.joints,
        [0x0001_0000, 0x0003_0002, 0x0005_0004, 0x0007_0006]
    );
    assert_eq!(packed.address, [37, 2, 0, 0]);
    let shader = naga::front::wgsl::parse_str(include_str!("compute.wgsl")).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&shader)
    .unwrap();
    assert_eq!(shader.entry_points[0].workgroup_size, [64, 1, 1]);
    assert_eq!(
        shader
            .global_variables
            .iter()
            .filter(|(_, v)| matches!(v.space, naga::AddressSpace::Storage { .. }))
            .count(),
        6
    );
    let mut limits = wgpu::Limits::default();
    budget::validate(&limits, true, true, true).unwrap();
    limits.max_vertex_attributes = 15;
    limits.max_vertex_buffers = 3;
    assert!(budget::validate(&limits, true, false, true).is_err());
    budget::validate(&limits, true, false, false).unwrap();
    limits.max_storage_buffers_per_shader_stage = 5;
    assert!(budget::validate(&limits, false, true, false).is_err());
    limits = wgpu::Limits::default();
    limits.max_compute_workgroups_per_dimension = 2;
    assert_eq!(budget::dispatch(&limits, 256).unwrap(), [2, 2]);
    assert!(budget::dispatch(&limits, 257).is_err());
    let mut nodes = vec![xor_asset::ModelDynamicNode {
        morph_weights: Vec::new(),
        source_index: 0,
        parent: None,
        local: xor_asset::ModelNodeTransform::Trs {
            translation: [1., 2., 3.],
            rotation: [0., 0., 0., 1.],
            scale: [-2., 0., 3.],
        },
    }];
    nodes.extend((1..8).map(|source_index| xor_asset::ModelDynamicNode {
        morph_weights: Vec::new(),
        source_index,
        parent: Some(0),
        local: xor_asset::ModelNodeTransform::Matrix(math::IDENTITY),
    }));
    let source = Arc::new(xor_asset::ModelDynamicScene {
        import_scale: 2.0,
        nodes,
        skins: vec![xor_asset::ModelSkin {
            source_index: 0,
            joints: (0..8).collect(),
            inverse_bind_matrices: vec![math::IDENTITY; 8],
        }],
        clips: vec![],
    });
    let (globals, banks) = math::bind_pose(&source).unwrap();
    assert_eq!(globals[0][0][0], -4.0);
    assert_eq!(globals[0][1][1], 0.0);
    assert_eq!(globals[0][3], [2., 4., 6., 1.]);
    let animation = Arc::new(crate::production::RenderMeshAnimation {
        source: source.clone(),
        primitives: vec![crate::production::RenderPrimitiveAnimation {
            morph_targets: Vec::new(),
            vertex_start: 0,
            vertex_count: 1,
            node: 0,
            skin: Some(xor_asset::ModelSkinBinding {
                skin: 0,
                vertices: vec![row],
                joint_bounds: vec![
                    Some(xor_asset::ModelJointBounds {
                        min: [-1.; 3],
                        max: [1.; 3]
                    });
                    8
                ],
            }),
        }],
    });
    let pose = Arc::new(pose::DerivedPose::bind(&animation).unwrap());
    let morph = morph::prepare(&animation, &pose, u64::MAX).unwrap();
    let actor = catalog::ActorSource {
        morph,
        object_id: Arc::from("actor"),
        scene_index: 0,
        mesh_key: "mesh".into(),
        mesh_revision: 1,
        animation,
        vertices: 0..1,
        bind: pose.clone(),
        rigid_bounds: vec![None],
    };
    let bound = bounds::local_bounds(&actor, &pose).unwrap();
    // 独立f64直接按作者八矩阵/权重变换box八角；不是复制WGSL的mat混合算法。
    for bits in 0..8 {
        let point =
            std::array::from_fn::<_, 3, _>(|a| if bits & (1 << a) == 0 { -1.0 } else { 1.0 });
        let expected = std::array::from_fn::<_, 3, _>(|a| {
            banks[0]
                .iter()
                .map(|m| 0.125 * (m[3][a] + (0..3).map(|c| m[c][a] * point[c]).sum::<f64>()))
                .sum::<f64>()
        });
        for (axis, value) in expected.into_iter().enumerate() {
            assert!(
                f64::from(bound.minimum[axis]) <= value && value <= f64::from(bound.maximum[axis])
            );
        }
    }
    assert!(cold_budget::check_bind(&source, 8).is_err());
    let mut invalid = math::IDENTITY;
    invalid[0][0] = f64::INFINITY;
    assert!(math::narrow(invalid).is_err());
}
