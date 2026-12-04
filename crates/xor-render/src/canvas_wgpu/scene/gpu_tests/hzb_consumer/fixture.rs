//! 不同mask的两个原view；真实未知动态source不能借静态AABB出具查询证明。
use super::*;
use crate::production::{
    RenderMeshAnimation, RenderMeshLodChain, RenderMeshLodLevel, RenderPrimitiveAnimation,
};
pub(super) fn config(lod: bool, spatial: bool, query: bool) -> ProductionRendererConfig {
    ProductionRendererConfig {
        // LOD参考关闭M2时沿原合法LOD路径，不请求与LOD互斥的单独M1。
        gpu_occlusion_producer: !lod || query,
        gpu_occlusion_culling: query,
        ..f::config(lod, spatial)
    }
}
fn mesh(key: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        key: key.into(),
        revision: 1,
        animation: None,
        uv1: None,
        vertices: [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]]
            .into_iter()
            .map(|position| RenderMeshVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
                tangent: [1., 0., 0., 1.],
            })
            .collect::<Vec<_>>()
            .into(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: 6,
            material_slot: 0,
            default_material: None,
        }],
    }
}
pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut dynamic = mesh("unknown-dynamic");
    dynamic.animation = Some(Arc::new(RenderMeshAnimation {
        source: Arc::new(xor_asset::ModelDynamicScene {
            import_scale: 1.,
            nodes: vec![xor_asset::ModelDynamicNode {
                source_index: 0,
                morph_weights: vec![],
                parent: None,
                local: xor_asset::ModelNodeTransform::Matrix([
                    [1., 0., 0., 0.],
                    [0., 1., 0., 0.],
                    [0., 0., 1., 0.],
                    [0., 0., 0., 1.],
                ]),
            }],
            skins: vec![],
            clips: vec![],
        }),
        primitives: vec![RenderPrimitiveAnimation {
            vertex_start: 0,
            vertex_count: 4,
            node: 0,
            skin: None,
            morph_targets: vec![],
        }],
    }));
    // 原quad的两个三角分成连续两bin，同真实VB/IB页和绑定键。
    // 覆盖/对象身份不变，Count必须实际压缩两条原Args，而非靠feature名证明。
    let mut wall = mesh("wall");
    let mut second = wall.submeshes[0].clone();
    wall.submeshes[0].index_count = 3;
    second.index_start = 3;
    second.index_count = 3;
    wall.submeshes.push(second);
    let assets = RenderAssetSnapshot {
        meshes: vec![
            wall,
            mesh("hidden"),
            mesh("hidden-other"),
            mesh("coarse"),
            dynamic,
        ],
        mesh_lods: vec![RenderMeshLodChain {
            base_mesh_key: "hidden".into(),
            base_revision: 1,
            revision: 1,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "coarse".into(),
                revision: 1,
                geometric_error_local: 0.001,
            }],
        }],
        ..Default::default()
    };
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.camera = Some(camera(3));
    for (id, key, pos, scale, layers) in [
        ("wall", "wall", [0.; 3], [2.5, 2.5, 1.], 1),
        ("hidden", "hidden", [-0.2, 0., -2.], [-0.15, 0.15, 1.], 3),
        (
            "hidden-other",
            "hidden-other",
            [0.2, 0.3, -2.5],
            [0.1, 0.1, 1.],
            3,
        ),
        (
            "unknown",
            "unknown-dynamic",
            [0.3, -0.3, -2.],
            [0.1, 0.1, 1.],
            3,
        ),
    ] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
        object.mesh_asset = Some(key.into());
        object.position = pos;
        object.scale = scale;
        object.layers = CanvasLayerMask::from_bits(layers);
        material(&mut object);
        scene.objects.push(object);
    }
    let mut large = CanvasSceneObject::new("large-offscreen", CanvasSceneShape::Cube);
    large.position = [0., 0., -3.];
    large.scale = [12., 12., 0.1];
    material(&mut large);
    scene.objects.push(large);
    let mut near = CanvasSceneObject::new("near-contact", CanvasSceneShape::Cube);
    near.position = [1.4, 1.4, 4.9];
    near.scale = [0.03, 0.03, 0.3];
    material(&mut near);
    scene.objects.push(near);
    // 支持盒真正跨far，避免零厚平面受原f32 VP舍入落到frustum外。
    let mut far = CanvasSceneObject::new("far-contact", CanvasSceneShape::Cube);
    far.position = [0., 0., -95.];
    far.scale = [0.05, 0.05, 0.3];
    material(&mut far);
    scene.objects.push(far);
    (scene, assets)
}
fn material(o: &mut CanvasSceneObject) {
    o.cast_shadows = true;
    o.material.use_inline = true;
    o.material.inline_surface.unlit = true;
    o.material.inline_surface.double_sided = true;
    o.material.inline_surface.base_color = if o.id == "wall" {
        [0.25, 0.5, 0.75, 1.]
    } else {
        [0.75, 0.25, 0.1, 1.]
    };
}
fn camera(mask: u32) -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [0., 0., 5.],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        rotation_degrees: [0.; 3],
        cull_mask: CanvasLayerMask::from_bits(mask),
        projection: CanvasProjection::Orthographic {
            vertical_size: 8.,
            near: 0.1,
            far: 100.,
        },
    }
}
pub(super) fn views() -> Vec<RenderCanvasRequest> {
    [(0, 48, 3), (48, 49, 2)]
        .into_iter()
        .enumerate()
        .map(|(slot, (x, w, mask))| RenderCanvasRequest {
            id: format!("e85-view-{slot}"),
            rect: PhysicalCanvasRect::new(x, 0, w, 65),
            profile: RenderCanvasProfile::Game,
            clear_color: [0., 0., 0., 1.],
            auxiliary_outputs: Default::default(),
            view_camera: Some(RenderViewCamera {
                camera: camera(mask),
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
        })
        .collect()
}
