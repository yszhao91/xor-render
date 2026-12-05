//! 冻结的CAD网格/相机输入及其受控遮挡体。
use super::*;
use crate::canvas::RenderViewCamera;
use crate::production::{RenderMeshAsset, RenderMeshVertex, RenderSubmesh};
use sha2::{Digest, Sha256};
#[path = "fixture/orthogonal.rs"]
mod orthogonal;
pub(super) use orthogonal::with_orthogonal_surfaces;

#[derive(serde::Deserialize)]
pub(super) struct Vertex {
    pub(super) position: [f32; 3],
    pub(super) normal: [f32; 3],
    pub(super) uv: [f32; 2],
    pub(super) tangent: [f32; 4],
}

#[derive(serde::Deserialize)]
pub(super) struct Transform {
    pub(super) position: [f32; 3],
    rotation: [f32; 3],
    scale: [f32; 3],
}

#[derive(serde::Deserialize)]
pub(super) struct Input {
    pub(super) schema: String,
    pub(super) source_sha256: String,
    pub(super) camera_sha256: String,
    pub(super) entity_id: String,
    pub(super) mesh_key: String,
    pub(super) view_camera: RenderViewCamera,
    pub(super) transform: Transform,
    pub(super) vertices: Vec<Vertex>,
    pub(super) indices: Vec<u32>,
    edge_indices: Vec<u32>,
    pub(super) surface_only: bool,
    double_sided: bool,
}

pub(super) fn load() -> (Input, String) {
    let path = std::env::var_os("XOR_COPLANAR_FIXTURE").expect("必须先执行CAD原显示导出，不得跳过");
    let bytes = std::fs::read(path).unwrap();
    let sha = format!("{:x}", Sha256::digest(&bytes));
    assert_eq!(
        sha,
        std::env::var("XOR_COPLANAR_FIXTURE_SHA256").expect("缺中性fixture SHA")
    );
    let input: Input = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(input.schema, "xor.coplanar-gpu-probe/v1");
    assert_eq!(
        input.source_sha256,
        "329542cc74b8c27e15274a3acbd257c52a782b682d2ad697e41600f973819e11"
    );
    assert_eq!(
        input.camera_sha256,
        "fc6e1936a660105825c6d3604fc0e6aba7d9a3480ec2568c8c80a5add5cb163a"
    );
    assert!(input.surface_only);
    assert!(!input.indices.is_empty() && !input.edge_indices.is_empty());
    (input, sha)
}

pub(super) fn assets(input: &Input) -> (RenderMeshAsset, RenderMeshAsset, String) {
    let vertices = input
        .vertices
        .iter()
        .map(|vertex| RenderMeshVertex {
            position: vertex.position,
            normal: vertex.normal,
            uv: vertex.uv,
            tangent: vertex.tangent,
        })
        .collect::<Vec<_>>();
    let asset = RenderMeshAsset {
        key: input.mesh_key.clone(),
        revision: 1,
        vertices: vertices.into(),
        indices: input.indices.clone().into(),
        uv1: None,
        animation: None,
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            index_start: 0,
            index_count: input.indices.len().try_into().unwrap(),
            material_slot: 0,
            edge_indices: Some(input.edge_indices.clone().into()),
            default_material: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
        }],
    };
    asset.validate().unwrap();
    let mut occluder = asset.clone();
    occluder.key = format!("{}-occluder", input.mesh_key);
    occluder.submeshes[0].edge_indices = Some(std::sync::Arc::from([]));
    occluder.validate().unwrap();
    let occluder_key = occluder.key.clone();
    (asset, occluder, occluder_key)
}

pub(super) fn source_object(input: &Input, asset_key: String) -> CanvasSceneObject {
    let mut object = CanvasSceneObject::new(input.entity_id.clone(), CanvasSceneShape::Plane);
    object.mesh_asset = Some(asset_key);
    object.position = input.transform.position;
    object.rotation_degrees = input.transform.rotation;
    object.scale = input.transform.scale;
    // 仅分离颜色判据；源几何、相机及opaque depth保持不变。
    object.material.inline_surface.unlit = true;
    object.material.inline_surface.base_color = [0.66, 0.72, 0.85, 1.];
    object.material.inline_surface.double_sided = input.double_sided;
    object
}

pub(super) fn occluder_object(
    input: &Input,
    asset_key: String,
    radial_scale: f32,
) -> (CanvasSceneObject, f32) {
    let eye = input.view_camera.camera.position;
    let object_position = input.transform.position;
    let camera_axis_separation_uu = (1.0 - radial_scale)
        * (0..3)
            .map(|axis| (eye[axis] - object_position[axis]).powi(2))
            .sum::<f32>()
            .sqrt();
    let mut object = CanvasSceneObject::new(
        format!("{}-occluder", input.entity_id),
        CanvasSceneShape::Plane,
    );
    object.mesh_asset = Some(asset_key);
    object.position = std::array::from_fn(|axis| {
        eye[axis] * (1.0 - radial_scale) + object_position[axis] * radial_scale
    });
    object.rotation_degrees = input.transform.rotation;
    object.scale = input
        .transform
        .scale
        .map(|component| component * radial_scale);
    object.material.inline_surface.unlit = true;
    object.material.inline_surface.base_color = [0.18, 0.82, 0.24, 1.];
    object.material.inline_surface.double_sided = input.double_sided;
    (object, camera_axis_separation_uu)
}

pub(super) fn warm(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    request: &RenderCanvasRequest,
    label: &str,
) {
    let encoded = super::super::shared_surface::encode(
        renderer,
        context,
        [64, 64],
        std::slice::from_ref(request),
    )
    .unwrap();
    context.queue().submit([encoded.encoder.finish()]);
    super::super::target_budget::support::wait(context.device());
    eprintln!("original renderer primed: {label}");
}
