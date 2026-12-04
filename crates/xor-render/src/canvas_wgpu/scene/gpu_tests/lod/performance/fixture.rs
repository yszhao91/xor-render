//! 自有共面网格和固定可见分布；高面数实际进入main VB/IB，没有CPU模拟选层。
use super::*;
use sha2::{Digest, Sha256};

pub(super) struct Fixture {
    pub case: model::Case,
    pub assets: RenderAssetSnapshot,
    pub scene: CanvasSceneSnapshot,
    pub identity: String,
    pub preparation_ns: u128,
}

fn mesh(key: &str, cells: u32) -> RenderMeshAsset {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for y in 0..=cells {
        for x in 0..=cells {
            let u = x as f32 / cells as f32;
            let v = y as f32 / cells as f32;
            vertices.push(RenderMeshVertex {
                position: [2.0 * u - 1.0, 2.0 * v - 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [u, v],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
        }
    }
    for y in 0..cells {
        for x in 0..cells {
            let a = y * (cells + 1) + x;
            indices.extend([a, a + 1, a + cells + 2, a, a + cells + 2, a + cells + 1]);
        }
    }
    let count = indices.len() as u32;
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
        revision: 1,
        vertices: vertices.into(),
        indices: indices.into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: count,
            material_slot: 0,
            default_material: None,
        }],
    }
}

pub(super) fn config(lod: bool) -> ProductionRendererConfig {
    let mut config = ProductionRendererConfig {
        gpu_mesh_lod: lod,
        gpu_visibility: true,
        gpu_spatial_visibility: false,
        gpu_occlusion_producer: false,
        mesh_lod_screen_error_pixels: 0.5,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        ..Default::default()
    };
    config.bloom.enabled = false;
    config
}

fn coordinate(index: u32, count: u32, radius: f32) -> [f32; 2] {
    let mut side = 1_u32;
    while side * side < count.max(1) {
        side += 1;
    }
    let axis = |n| {
        if side == 1 {
            0.0
        } else {
            (n as f32 / (side - 1) as f32 * 2.0 - 1.0) * radius
        }
    };
    [axis(index % side), axis(index / side)]
}

impl Fixture {
    pub fn new(case: model::Case) -> Self {
        let started = Instant::now();
        let assets = RenderAssetSnapshot {
            meshes: vec![mesh("fine", case.cells), mesh("coarse", 1)],
            mesh_lods: vec![RenderMeshLodChain {
                base_mesh_key: "fine".into(),
                base_revision: 1,
                revision: 1,
                levels: vec![RenderMeshLodLevel {
                    mesh_key: "coarse".into(),
                    revision: 1,
                    geometric_error_local: 0.125,
                }],
            }],
            ..Default::default()
        };
        let mut scene = CanvasSceneSnapshot::default();
        scene.environment.mode = EnvironmentMode::Disabled;
        scene.camera = Some(CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
            position: [0.0, 0.0, 8.0],
            target: Some([0.0; 3]),
            up: Some([0.0, 1.0, 0.0]),
            rotation_degrees: [0.0; 3],
            projection: CanvasProjection::Perspective {
                vertical_fov_degrees: 60.0,
                near: 0.1,
                far: 100.0,
            },
        });
        for index in 0..case.sources {
            let (xy, z) = if index < case.near() {
                (coordinate(index, case.near(), 0.6), 5.0)
            } else if index < case.visible() {
                (
                    coordinate(index - case.near(), case.visible() - case.near(), 4.5),
                    -12.0,
                )
            } else {
                ([10000.0 + index as f32, 0.0], -12.0)
            };
            let mut object =
                CanvasSceneObject::new(format!("p-{index:05}"), CanvasSceneShape::Plane);
            object.mesh_asset = Some("fine".into());
            object.position = [xy[0], xy[1], z];
            object.scale = [0.03; 3];
            object.cast_shadows = false;
            object.material.inline_surface.emissive_color = [0.25, 0.5, 1.0];
            object.material.inline_surface.emissive_strength = 1.0;
            object.material.inline_surface.double_sided = true;
            scene.objects.push(object);
        }
        // 相同fixture被两模式借用。签名编码原f32位码/索引，计时段外计算。
        let mut hash = Sha256::new();
        hash.update(serde_json::to_vec(&case).unwrap());
        for value in [0.125_f32, 0.03, 0.25, 0.5, 1.0, 8.0, 60.0, 0.1, 100.0] {
            hash.update(value.to_bits().to_le_bytes());
        }
        for mesh in &assets.meshes {
            hash.update(mesh.key.as_bytes());
            for v in mesh.vertices.iter() {
                for value in v
                    .position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.uv)
                    .chain(v.tangent)
                {
                    hash.update(value.to_bits().to_le_bytes());
                }
            }
            for index in mesh.indices.iter() {
                hash.update(index.to_le_bytes());
            }
        }
        for object in &scene.objects {
            hash.update(object.id.as_bytes());
            for value in object.position.into_iter().chain(object.scale) {
                hash.update(value.to_bits().to_le_bytes());
            }
        }
        let identity = format!("{:x}", hash.finalize());
        Self {
            case,
            assets,
            scene,
            identity,
            preparation_ns: started.elapsed().as_nanos(),
        }
    }

    pub fn manual(&self) -> CanvasSceneSnapshot {
        let mut scene = self.scene.clone();
        for (index, object) in scene.objects.iter_mut().enumerate() {
            object.mesh_asset = Some(
                if self.case.level(index as u32) == 1 {
                    "coarse"
                } else {
                    "fine"
                }
                .into(),
            );
        }
        scene
    }

    pub fn margins(&self) -> serde_json::Value {
        let f = 1.0 / (std::f64::consts::PI / 6.0).tan();
        let e = f64::from(0.125_f32) * f64::from(0.03_f32);
        let near = 512.0 * f * e / 3.0;
        // 远plane全层局部域半径.03，完整误差球深度扰动后保守导数上界。
        let far = 512.0 * f * e * (20.0 + 4.5 + 0.03) / ((20.0 - e) * (20.0 - e));
        assert!(near > 1.0 && far < 0.25);
        serde_json::json!({"near_Y_witness_pixels":near,"far_all_axes_bound_pixels":far,
            "threshold_pixels":0.5,"declared_local_error":0.125,"world_error":e,
            "near_depth":3,"far_depth":20,"near_xy_abs_max":0.6,"far_xy_abs_max":4.5,
            "extent":model::EXTENT,"claim":"自有非临界f64几何输入界，不是GPU数值证书/实测误差"})
    }
}
