//! 冻结E30 Delta行为的测试参考；不进入产品编译，不复用E31的预留/排序/矩阵目录。
//! 来源：R1-FORWARD-PLUS-AFFINE-2026-10-02-FINAL/source.json。
//! instances/planning.rs SHA256 0e5750e5bd783acceca731f074398d5d0be39f28a932c177c4d69133261f9fcf
//! instances/preparation.rs SHA256 bda10cf06294e843539855d3063793939fad4817839858ed54932329c075999a
//! 参考底稿保留原身份/材料/工具行为；E49/E51适配整数层，E50迁移business tint。
//! 上述SHA只标记历史底稿，当前参考不再是该原件的逐字副本。
use super::super::bounds::SceneBounds;
use super::super::materials::MaterialParameters;
use super::super::mesh::{PrimitiveMeshes, SceneMesh, build_scene, geometry::business_tint};
use super::*;
use crate::canvas_wgpu::object_transform;
use crate::production::{
    CompiledMaterialLibrary, RenderMeshAsset, RenderMeshVertex, RenderSubmesh,
};
use xor_math::{Mat4, Vec3};

pub(super) struct FrozenChanges {
    source_records: Option<Vec<usize>>,
    states: Vec<(usize, InstanceState)>,
    surfaces: Vec<(usize, crate::production::RenderMaterialSurface)>,
    pub(super) writes: Vec<(u32, SceneInstance)>,
    materials: Vec<(u32, MaterialParameters)>,
    pub(super) transforms: Vec<(usize, [[f32; 4]; 4])>,
}

impl FrozenChanges {
    pub(super) fn assert_current(&self, current: &InstanceChanges) {
        assert_eq!(self.source_records, current.source_records);
        assert!(self.states == current.states);
        assert_eq!(self.surfaces, current.surfaces);
        assert_eq!(self.writes, current.writes);
        assert_eq!(self.materials, current.materials);
        assert!(
            self.transforms
                .iter()
                .copied()
                .eq(current.prepared_transforms())
        );
    }

    pub(super) fn assert_reference(&self, other: &Self) {
        assert_eq!(self.source_records, other.source_records);
        assert!(self.states == other.states);
        assert_eq!(self.surfaces, other.surfaces);
        assert_eq!(self.writes, other.writes);
        assert_eq!(self.materials, other.materials);
        assert_eq!(self.transforms, other.transforms);
    }

    /// 实际Vec capacity，非len推算；堆/分配器头及排序栈不在此统计。
    pub(super) fn capacity(&self) -> [usize; 5] {
        [
            self.states.capacity(),
            self.writes.capacity(),
            self.transforms.capacity(),
            std::mem::size_of::<(usize, [[f32; 4]; 4])>(),
            vec_bytes(&self.states)
                + vec_bytes(&self.writes)
                + vec_bytes(&self.transforms)
                + vec_bytes(&self.surfaces)
                + vec_bytes(&self.materials),
        ]
    }
}

pub(super) fn vec_bytes<T>(values: &Vec<T>) -> usize {
    values.capacity() * std::mem::size_of::<T>()
}

/// RESERVE=false保持冻结E30的Vec增长和大载荷排序；true仅消融k预留。
/// const参数在Release单态化，false参考不增加逐对象策略分支。
pub(super) fn plan<const RESERVE: bool>(
    cache: &PersistentInstances,
    scene: &CanvasSceneSnapshot,
    indices: &[usize],
    mesh: &SceneMesh,
) -> Option<FrozenChanges> {
    let gizmo_mode = CanvasGizmoMode::Hidden;
    let numeric_material = true;
    let remap_sources = false;
    let mesh = Some(mesh);
    if !cache.valid || cache.gizmo_mode != gizmo_mode {
        return None;
    }
    let objects = indices
        .iter()
        .map(|&index| (index, scene.objects.get(index)));
    let changed_capacity = objects.size_hint().0;
    let mut changes = FrozenChanges {
        source_records: remap_sources.then(|| Vec::with_capacity(cache.source_records.len())),
        states: Vec::new(),
        writes: Vec::new(),
        surfaces: Vec::new(),
        materials: Vec::new(),
        transforms: Vec::new(),
    };
    for (source, object) in objects {
        let object = object?;
        let index = if remap_sources {
            *cache.identities.get(object.id.as_str())?
        } else {
            *cache.source_records.get(source)?
        };
        let record = cache.records.get(index)?;
        if record.id.as_ref() != object.id.as_str() {
            return None;
        }
        if let Some(remap) = &mut changes.source_records {
            remap.push(index);
        }
        if !record.compatible(object, numeric_material) {
            return None;
        }
        if record.material.inline_surface != object.material.inline_surface {
            let parameters = MaterialParameters::from_inline(
                &object.material.inline_surface,
                &object.material.inline_textures,
            );
            changes
                .materials
                .extend(record.inline_slots.iter().map(|slot| (*slot, parameters)));
            changes
                .surfaces
                .push((index, object.material.inline_surface.clone()));
        }
        let state = InstanceState::from(object);
        if state == record.state {
            continue;
        }
        if gizmo_mode != CanvasGizmoMode::Hidden && state.selected != record.state.selected {
            return None;
        }
        if !record.slots.is_empty() {
            let instance = prepare(record, object, mesh)?;
            if RESERVE && changes.writes.is_empty() {
                changes.writes.reserve(changed_capacity);
            }
            if mesh.is_some()
                && (state.position != record.state.position
                    || state.rotation != record.state.rotation
                    || state.scale != record.state.scale)
            {
                if RESERVE && changes.transforms.is_empty() {
                    changes.transforms.reserve(changed_capacity);
                }
                changes.transforms.push((source, instance.model));
            }
            changes
                .writes
                .extend(record.slots.iter().map(|slot| (*slot, instance)));
        }
        if (state.position != record.state.position
            || state.layers != record.state.layers
            || state.lighting_layers != record.state.lighting_layers)
            && !record.gizmo_slots.is_empty()
        {
            if RESERVE && changes.writes.is_empty() {
                changes.writes.reserve(changed_capacity);
            }
            let p = state.position;
            let gizmo = SceneInstance::new(
                Mat4::from_translation(Vec3::new(p[0], p[1], p[2])),
                [1.0; 4],
            )
            .with_layers(state.layers)
            .with_lighting_layers(state.lighting_layers)
            .with_debug_passthrough();
            changes
                .writes
                .extend(record.gizmo_slots.iter().map(|slot| (*slot, gizmo)));
        }
        if RESERVE && changes.states.is_empty() {
            changes.states.reserve(changed_capacity);
        }
        changes.states.push((index, state));
    }
    changes.writes.sort_unstable_by_key(|(slot, _)| *slot);
    changes.materials.sort_unstable_by_key(|(slot, _)| *slot);
    Some(changes)
}

// 冻结E30的准备体；不调用可能继续演进的产品prepare，避免参考随优化一起改变。
fn prepare(
    record: &InstanceRecord,
    object: &CanvasSceneObject,
    mesh: Option<&SceneMesh>,
) -> Option<SceneInstance> {
    let same_basis =
        record.state.rotation == object.rotation_degrees && record.state.scale == object.scale;
    let mut instance = if let Some(mesh) = mesh.filter(|_| same_basis) {
        let slot = *record.slots.first()? as usize;
        if mesh.instance_objects.get(slot)?.as_deref() != Some(object.id.as_str()) {
            return None;
        }
        let mut instance = *mesh.instances.get(slot)?;
        if record.state.position != object.position {
            let [x, y, z] = object.position;
            instance.model[3] = [x, y, z, 1.0];
            let row = instance.normal[2];
            instance.normal[2][3] = -((row[0] * x + row[1] * y) + row[2] * z);
        }
        instance
    } else {
        SceneInstance::new(object_transform(object), business_tint())
    };
    instance.tint = business_tint();
    Some(
        instance
            .with_interaction(object.selected, object.hovered)
            .with_layers(object.layers.bits())
            .with_lighting_layers(object.lighting_layers.bits()),
    )
}

// 公平对照共享同一份数据；构造过程完全位于计时外。
pub(super) struct Fixture {
    pub(super) scene: CanvasSceneSnapshot,
    pub(super) mesh: SceneMesh,
    pub(super) cache: PersistentInstances,
    pub(super) bounds: SceneBounds,
}

pub(super) fn fixture(count: usize, split_batches: bool) -> Fixture {
    let scene = CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.scale = [0.002; 3];
                object.position = if i % 100 < 1 {
                    [
                        (i % 1000) as f32 * 0.004 - 2.0,
                        (i / 1000) as f32 * 0.004 - 2.0,
                        0.0,
                    ]
                } else {
                    [10000.0 + (i % 1000) as f32 * 0.004, 0.0, 0.0]
                };
                object.cast_shadows = false;
                object.mesh_asset = Some("fixture-cube".into());
                object.material.inline_surface.roughness = 0.04 + 0.9 * (i % 256) as f32 / 256.0;
                object.material.inline_surface.double_sided = split_batches && i % 2 == 0;
                object
            })
            .collect(),
        ..Default::default()
    };
    let (vertices, indices) = crate::MeshBuilder::cube(2.0);
    let asset = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "fixture-cube".into(),
        revision: 1,
        vertices: vertices
            .iter()
            .map(|v| RenderMeshVertex {
                position: v.position,
                normal: v.normal,
                uv: v.uv,
                tangent: v.tangent,
            })
            .collect::<Vec<_>>()
            .into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: indices.len() as u32,
            material_slot: 0,
            default_material: None,
        }],
        indices: indices.into(),
    };
    let assets = HashMap::from([(asset.key.clone(), asset)]);
    let primitives = PrimitiveMeshes::new();
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &primitives,
        &assets,
        &CompiledMaterialLibrary::default(),
        true,
    );
    let bounds = SceneBounds::build(&scene, &primitives, &assets).unwrap();
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
    Fixture {
        scene,
        mesh,
        cache,
        bounds,
    }
}
