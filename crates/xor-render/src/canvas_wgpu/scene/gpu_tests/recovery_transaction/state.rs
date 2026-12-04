//! 真实资源句柄必须配对租约；拒绝前后同时核对GPU版本、CPU镜像和权威待处理输入。
use super::super::{asset_admission, resident_texture::support as resident};
use super::*;
use std::collections::{HashMap, HashSet};

type IdentityState = (usize, Vec<[u32; 4]>, (usize, usize, usize, u64));

type BufferOwner = (wgpu::Buffer, ResourceLease);

pub(super) fn buffers(renderer: &WgpuCanvasRenderer) -> Vec<wgpu::Buffer> {
    let scene = &renderer.scene;
    let mut result: Vec<_> = scene
        .geometry_pages
        .test_pages()
        .into_iter()
        .flatten()
        .map(|(buffer, _lease)| buffer)
        .collect();
    if let Some(table) = scene.instance_buffers.storage_buffers() {
        result.extend(table.into_iter().cloned());
    }
    if let Some(attributes) = scene.instance_buffers.attribute_buffer() {
        result.push(attributes.clone());
    }
    if let Some(material) = scene.instance_buffers.material_buffer() {
        result.push(material.clone());
    }
    if let Some(bounds) = scene.instance_buffers.bounds_buffer() {
        result.push(bounds.clone());
    }
    result
}

fn light_owners(renderer: &WgpuCanvasRenderer) -> Vec<BufferOwner> {
    let state = &renderer.scene.local_lighting;
    let mut result = vec![(state.table.buffer.clone(), state.table.lease.clone())];
    for view in &state.views {
        result.extend(view.test_resources());
    }
    result
}

/// 与buffers()按同样顺序保留真实分配，拒绝观察期间不能提前退款。
fn buffer_leases(renderer: &WgpuCanvasRenderer) -> Vec<ResourceLease> {
    let scene = &renderer.scene;
    let instances = &scene.instance_buffers;
    let mut result: Vec<_> = scene
        .geometry_pages
        .test_leases()
        .into_iter()
        .flatten()
        .collect();
    if let Some(leases) = instances.storage_leases() {
        result.extend(leases.into_iter().cloned());
    }
    result.extend(instances.attribute_lease().cloned());
    result.extend(instances.material_lease().cloned());
    result.extend(instances.bounds_lease().cloned());
    assert_eq!(result.len(), buffers(renderer).len());
    result
}

pub(super) struct FrozenState {
    cpu: asset_admission::Snapshot,
    identities: Option<IdentityState>,
    buffers: Vec<wgpu::Buffer>,
    buffer_leases: Vec<ResourceLease>,
    bindings: Vec<wgpu::BindGroup>,
    binding_leases: Vec<ResourceLease>,
    scene_group: super::super::super::instance_binding::SceneBindGroup,
    targets: frame::TargetHandles,
    target_groups: frame::TargetBindings,
    target_leases: Vec<ResourceLease>,
    texture: super::super::resident_texture::TextureOwner,
    bank: [super::super::resident_texture::TextureOwner; 4],
    lights: Vec<BufferOwner>,
    light_groups: Vec<super::super::super::instance_binding::SceneBindGroup>,
    dirty: (bool, bool, bool),
    scope_reset: bool,
    pending: HashSet<usize>,
    indices: HashMap<String, usize>,
    source: CanvasSceneSnapshot,
    assets: RenderAssetSnapshot,
    revision: u64,
    cached_scene: CanvasSceneSnapshot,
    cache_probe: Option<(usize, usize, usize)>,
    capacities: (u64, u64, u64),
    budgets: [u64; 3],
    frame_index: u64,
}

impl FrozenState {
    pub(super) fn capture(
        renderer: &WgpuCanvasRenderer,
        cached_scene: &CanvasSceneSnapshot,
    ) -> Self {
        assert!(
            cache_probe(renderer, cached_scene).is_some(),
            "拒绝对照必须从真实有效CPU缓存开始"
        );
        Self {
            cpu: asset_admission::snapshot(renderer),
            identities: identities(renderer),
            buffers: buffers(renderer),
            buffer_leases: buffer_leases(renderer),
            bindings: asset_admission::material_bindings(renderer),
            binding_leases: renderer
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_binding_leases(),
            scene_group: renderer.scene.uniform_bind_group.clone(),
            targets: frame::target_handles(renderer),
            target_groups: frame::target_bindings(renderer),
            target_leases: renderer
                .scene
                .targets
                .as_ref()
                .unwrap()
                .resource_leases()
                .to_vec(),
            texture: resident::owner(renderer, "paint"),
            bank: resident::bank(renderer),
            lights: light_owners(renderer),
            light_groups: renderer.scene.local_lighting.bindings.clone(),
            dirty: (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty,
            ),
            scope_reset: renderer.scene.instance_buffers.scope_reset_pending(),
            pending: renderer.pending_instances.clone(),
            indices: renderer.object_indices.clone(),
            source: renderer.scene_snapshot.clone(),
            assets: renderer.asset_snapshot.clone(),
            revision: renderer.scene_revision,
            cached_scene: cached_scene.clone(),
            cache_probe: cache_probe(renderer, cached_scene),
            capacities: (
                renderer.scene.bounds.capacity_bytes(),
                renderer.scene.instance_cache.capacity_bytes(),
                renderer.scene.instance_buffers.cpu_table_capacity_bytes(),
            ),
            budgets: budgets(renderer),
            frame_index: renderer.diagnostics().frame_index,
        }
    }

    pub(super) fn assert_unchanged(&self, renderer: &WgpuCanvasRenderer) {
        assert_eq!(asset_admission::snapshot(renderer), self.cpu);
        assert_eq!(identities(renderer), self.identities);
        assert_eq!(buffers(renderer), self.buffers);
        let actual = buffer_leases(renderer);
        assert_eq!(actual.len(), self.buffer_leases.len());
        for (current, old) in actual.iter().zip(&self.buffer_leases) {
            assert!(current.same_allocation(old));
        }
        assert!(
            !self.binding_leases.is_empty(),
            "材质绑定观察必须保留实际参数票据"
        );
        assert_eq!(asset_admission::material_bindings(renderer), self.bindings);
        assert_eq!(renderer.scene.uniform_bind_group, self.scene_group);
        assert_eq!(frame::target_handles(renderer), self.targets);
        assert_eq!(frame::target_bindings(renderer), self.target_groups);
        for (actual, old) in renderer
            .scene
            .targets
            .as_ref()
            .unwrap()
            .resource_leases()
            .iter()
            .zip(&self.target_leases)
        {
            assert!(actual.same_allocation(old));
        }
        let texture = resident::owner(renderer, "paint");
        assert_eq!(texture.0, self.texture.0);
        assert!(texture.1.same_allocation(&self.texture.1));
        for (actual, old) in resident::bank(renderer).iter().zip(&self.bank) {
            assert_eq!(actual.0, old.0);
            assert!(actual.1.same_allocation(&old.1));
        }
        let lights = light_owners(renderer);
        assert_eq!(lights.len(), self.lights.len());
        for (actual, old) in lights.iter().zip(&self.lights) {
            assert_eq!(actual.0, old.0);
            assert!(actual.1.same_allocation(&old.1));
        }
        assert_eq!(renderer.scene.local_lighting.bindings, self.light_groups);
        assert_eq!(
            (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty
            ),
            self.dirty
        );
        assert_eq!(
            renderer.scene.instance_buffers.scope_reset_pending(),
            self.scope_reset
        );
        assert_eq!(renderer.pending_instances, self.pending);
        assert_eq!(renderer.object_indices, self.indices);
        assert_eq!(renderer.scene_snapshot, self.source);
        assert_eq!(renderer.asset_snapshot, self.assets);
        assert_eq!(renderer.scene_revision, self.revision);
        assert_eq!(
            (
                renderer.scene.bounds.capacity_bytes(),
                renderer.scene.instance_cache.capacity_bytes(),
                renderer.scene.instance_buffers.cpu_table_capacity_bytes()
            ),
            self.capacities
        );
        assert_eq!(
            cache_probe(renderer, &self.cached_scene),
            self.cache_probe,
            "拒绝不得invalidate原CPU实例镜像"
        );
        assert_eq!(
            budgets(renderer),
            self.budgets,
            "失败须退未来target/texture/light全部预留"
        );
        assert_eq!(renderer.diagnostics().frame_index, self.frame_index);
    }
}

pub(super) fn budgets(renderer: &WgpuCanvasRenderer) -> [u64; 3] {
    [
        renderer.scene.target_budget.used_bytes(),
        renderer.scene.resident_texture_budget.used_bytes(),
        renderer.scene.local_lighting.budget.used_bytes(),
    ]
}

fn cache_probe(
    renderer: &WgpuCanvasRenderer,
    scene: &CanvasSceneSnapshot,
) -> Option<(usize, usize, usize)> {
    renderer
        .scene
        .instance_cache
        .plan(scene, renderer.gizmo_mode)
        .map(|plan| {
            (
                plan.writes.len(),
                plan.materials.len(),
                plan.transforms.len(),
            )
        })
}

fn identities(renderer: &WgpuCanvasRenderer) -> Option<IdentityState> {
    let crate::canvas_wgpu::scene::instance_buffers::InstanceBuffers::SceneTables(tables) =
        &renderer.scene.instance_buffers
    else {
        return None;
    };
    Some((
        tables.test_object_count(),
        (0..renderer.scene.mesh.instances.len())
            .map(|draw| tables.test_reference(draw))
            .collect(),
        tables.test_material_state(),
    ))
}
