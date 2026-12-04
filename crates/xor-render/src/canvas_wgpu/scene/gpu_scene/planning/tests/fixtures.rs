//! 真实CPU装配输入与只借用现存CPU行的对照基线。
use super::*;
pub(super) fn inputs() -> (CanvasSceneSnapshot, SceneMesh, SceneBounds) {
    let mut draw = CanvasSceneObject::new("draw", CanvasSceneShape::Cube);
    draw.mesh_asset = Some("two-submeshes".into());
    draw.selected = true;
    draw.position = [3.0, 2.0, 1.0];
    let mut hidden = CanvasSceneObject::new("hidden", CanvasSceneShape::Cube);
    hidden.visible = false;
    hidden.hovered = true;
    let mut proxy = CanvasSceneObject::new("pick-only", CanvasSceneShape::Plane);
    proxy.renderable = false;
    let scene = CanvasSceneSnapshot {
        objects: vec![draw, hidden, proxy],
        ..Default::default()
    };
    let asset = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "two-submeshes".into(),
        revision: 1,
        vertices: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .into(),
        indices: vec![0, 1, 2, 0, 1, 2].into(),
        submeshes: (0..2)
            .map(|i| RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: i * 3,
                index_count: 3,
                material_slot: i,
                default_material: None,
            })
            .collect(),
    };
    asset.validate().unwrap();
    let assets = HashMap::from([(asset.key.clone(), asset)]);
    let primitives = PrimitiveMeshes::new();
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Move,
        &primitives,
        &assets,
        &CompiledMaterialLibrary::default(),
        true,
    );
    let bounds = SceneBounds::build(&scene, &primitives, &assets).unwrap();
    (scene, mesh, bounds)
}

pub(super) fn retained<T>(values: &[T]) -> TableBase<'_, T> {
    TableBase {
        capacity: 1 << 20,
        values,
        label: "CPU 当前表对照",
    }
}

pub(super) fn from_rows(plan: &GpuScenePlan) -> PlanningBase<'_> {
    PlanningBase {
        bounds: None,
        transforms: retained(&plan.transforms.values),
        appearances: retained(&plan.appearances.values),
        references: retained(&plan.references.values),
        metadata: retained(&plan.metadata.values),
        materials: retained(&plan.materials.values),
        material_slots: plan.material_slots.clone(),
        identities: plan.identities.clone(),
    }
}
