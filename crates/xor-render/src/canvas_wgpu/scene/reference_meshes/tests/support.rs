use super::*;

pub(super) fn sources(count: usize) -> HashMap<String, RenderMeshAsset> {
    let mut vertices = Vec::with_capacity(count * 3);
    for index in 0..count {
        let x = index as f32 * 2.;
        for position in [[x - 0.8, -1., 0.], [x + 0.8, -1., 0.], [x, 1., 0.]] {
            vertices.push(RenderMeshVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
                tangent: [1., 0., 0., 1.],
            });
        }
    }
    let source = RenderMeshAsset {
        key: "mesh".into(),
        revision: 1,
        animation: None,
        uv1: None,
        vertices: vertices.into(),
        indices: (0..count as u32 * 3).collect::<Vec<_>>().into(),
        submeshes: vec![RenderSubmesh {
            primitive: RenderPrimitiveBinding::Surface,
            edge_indices: None,
            index_start: 0,
            index_count: count as u32 * 3,
            material_slot: 0,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
            default_material: None,
        }],
    };
    source.validate().unwrap();
    HashMap::from([("mesh".into(), source)])
}

pub(super) fn object(id: &str) -> CanvasSceneObject {
    let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Cube);
    object.mesh_asset = Some("mesh".into());
    object
}

pub(super) fn camera(far: f32) -> OrbitCamera {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(crate::canvas_scene::CanvasSceneCamera {
        position: [0., 0., 10.],
        rotation_degrees: [0.; 3],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        projection: crate::canvas_scene::CanvasProjection::Orthographic {
            vertical_size: 8.,
            near: 1.,
            far,
        },
    });
    camera
}

pub(super) fn query<'a>(
    indices: &'a ReferenceMeshes,
    sources: &'a HashMap<String, RenderMeshAsset>,
) -> ReferenceMeshQuery<'a> {
    ReferenceMeshQuery { indices, sources }
}

pub(super) fn prepare(
    scene: &CanvasSceneSnapshot,
    sources: &HashMap<String, RenderMeshAsset>,
    limit: u64,
    cancel: Option<&AtomicBool>,
) -> Result<ReferenceMeshes, crate::canvas_wgpu::CanvasRenderError> {
    ReferenceMeshes::prepare(
        scene,
        &super::super::super::mesh::SceneMeshAssetView {
            meshes: sources,
            terrains: &HashMap::new(),
            controls: &HashMap::new(),
            lods: &HashMap::new(),
            max_buffer_size: u64::MAX,
            geometry_page_bytes: 1 << 20,
            geometry_prepare_limit_bytes: limit,
            joint_cpu_limit: Some(limit),
            lod_enabled: false,
            cancel,
        },
        limit,
    )
}
