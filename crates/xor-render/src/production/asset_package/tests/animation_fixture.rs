//! 独立手写bind空间、source身份和三插值，不借Importer制造expected。
use super::*;
use xor_asset::*;
pub(super) fn package() -> (RenderAssetSnapshot, RuntimeRenderOptions) {
    let (mut assets, options) = fixture::package();
    assets.mesh_lods.clear();
    assets.meshes.truncate(1);
    let mesh = &mut assets.meshes[0];
    mesh.vertices = (0..6)
        .map(|i| RenderMeshVertex {
            position: [i as f32, (i % 2) as f32, -0.0],
            normal: [0., 0., 1.],
            uv: [0., 0.],
            tangent: [1., 0., 0., 1.],
        })
        .collect::<Vec<_>>()
        .into();
    mesh.indices = Arc::from([0, 1, 2, 3, 4, 5]);
    let trs = |scale| ModelNodeTransform::Trs {
        translation: [-0.0, 0., 0.],
        rotation: [0., 0., 0., 1.],
        scale,
    };
    let clip = ModelAnimationClip {
        source_index: 17,
        name: "同名也保留源索引".into(),
        samplers: vec![
            ModelAnimationSampler {
                source_index: 6,
                interpolation: ModelAnimationInterpolation::Step,
                times: vec![1., 2.],
                values: ModelAnimationValues::Vec3(vec![[0.; 3], [2., 0., 0.]]),
            },
            ModelAnimationSampler {
                source_index: 9,
                interpolation: ModelAnimationInterpolation::Linear,
                times: vec![1., 2.],
                values: ModelAnimationValues::Vec4(vec![[0., 0., 0., 1.], [0., 0., 0., -1.]]),
            },
            ModelAnimationSampler {
                source_index: 13,
                interpolation: ModelAnimationInterpolation::CubicSpline,
                times: vec![1., 2.],
                values: ModelAnimationValues::Vec3(vec![
                    [0.; 3], [1.; 3], [0.5; 3], [0.5; 3], [0.; 3], [0.; 3],
                ]),
            },
        ],
        channels: vec![
            ModelAnimationChannel {
                node: 1,
                sampler: 0,
                target: ModelAnimationTarget::Translation,
            },
            ModelAnimationChannel {
                node: 1,
                sampler: 1,
                target: ModelAnimationTarget::Rotation,
            },
            ModelAnimationChannel {
                node: 2,
                sampler: 2,
                target: ModelAnimationTarget::Scale,
            },
        ],
    };
    let mut same_name = clip.clone();
    same_name.source_index = 31;
    let source = Arc::new(ModelDynamicScene {
        import_scale: -2.,
        nodes: vec![
            ModelDynamicNode {
                source_index: 91,
                morph_weights: Vec::new(),
                parent: None,
                local: trs([1.; 3]),
            },
            ModelDynamicNode {
                source_index: 4,
                morph_weights: Vec::new(),
                parent: Some(0),
                local: trs([1.; 3]),
            },
            ModelDynamicNode {
                source_index: 53,
                morph_weights: Vec::new(),
                parent: Some(0),
                local: trs([0.; 3]),
            },
        ],
        skins: vec![ModelSkin {
            source_index: 11,
            joints: vec![1],
            inverse_bind_matrices: vec![std::array::from_fn(|c| {
                std::array::from_fn(|r| if c == r { 1. } else { 0. })
            })],
        }],
        clips: vec![clip, same_name],
    });
    mesh.animation = Some(Arc::new(RenderMeshAnimation {
        source,
        primitives: vec![
            RenderPrimitiveAnimation {
                vertex_start: 0,
                vertex_count: 3,
                node: 1,
                morph_targets: Vec::new(),
                skin: Some(ModelSkinBinding {
                    skin: 0,
                    vertices: vec![
                        ModelSkinVertex {
                            joints: [0; 8],
                            weights: [1., 0., 0., 0., 0., 0., 0., 0.]
                        };
                        3
                    ],
                    joint_bounds: vec![Some(ModelJointBounds {
                        min: [0., 0., -0.0],
                        max: [2., 1., -0.0],
                    })],
                }),
            },
            RenderPrimitiveAnimation {
                vertex_start: 3,
                vertex_count: 3,
                node: 2,
                morph_targets: Vec::new(),
                skin: None,
            },
        ],
    }));
    let mut alias = mesh.clone();
    alias.key = "dynamic-alias".into();
    assets.meshes.push(alias);
    (assets, options)
}
