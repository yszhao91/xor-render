//! 拒绝观察必须把实际Buffer/BG与同分配票据一起持有。
use super::{fixture::*, *};

pub(super) struct FrozenState {
    cpu: super::super::asset_admission::Snapshot,
    attribute: (wgpu::Buffer, ResourceLease),
    uniforms: Vec<(wgpu::Buffer, ResourceLease)>,
    groups: Vec<wgpu::BindGroup>,
    _group_leases: Vec<ResourceLease>,
    scene_group: crate::canvas_wgpu::scene::instance_binding::SceneBindGroup,
    diagnostics: crate::production::ProductionFrameDiagnostics,
    dirty: (bool, bool, bool),
    revision: u64,
}

impl FrozenState {
    pub(super) fn capture(renderer: &WgpuCanvasRenderer) -> Self {
        let instances = &renderer.scene.instance_buffers;
        Self {
            cpu: super::super::asset_admission::snapshot(renderer),
            attribute: (
                instances.attribute_buffer().unwrap().clone(),
                instances.attribute_lease().unwrap().clone(),
            ),
            uniforms: uniform_owners(renderer),
            groups: super::super::asset_admission::material_bindings(renderer),
            _group_leases: renderer
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_binding_leases(),
            scene_group: renderer.scene.uniform_bind_group.clone(),
            diagnostics: renderer.diagnostics().clone(),
            dirty: (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty,
            ),
            revision: renderer.scene_revision,
        }
    }

    pub(super) fn assert_unchanged(&self, renderer: &WgpuCanvasRenderer) {
        assert_eq!(super::super::asset_admission::snapshot(renderer), self.cpu);
        let instances = &renderer.scene.instance_buffers;
        assert_eq!(instances.attribute_buffer().unwrap(), &self.attribute.0);
        assert!(instances
            .attribute_lease()
            .unwrap()
            .same_allocation(&self.attribute.1));
        let current = uniform_owners(renderer);
        assert_eq!(current.len(), self.uniforms.len());
        for ((buffer, lease), (old_buffer, old_lease)) in current.iter().zip(&self.uniforms) {
            assert_eq!(buffer, old_buffer);
            assert!(lease.same_allocation(old_lease));
        }
        assert_eq!(
            super::super::asset_admission::material_bindings(renderer),
            self.groups
        );
        assert_eq!(renderer.scene.uniform_bind_group, self.scene_group);
        assert_eq!(renderer.diagnostics(), &self.diagnostics);
        assert_eq!(
            (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty
            ),
            self.dirty
        );
        assert_eq!(renderer.scene_revision, self.revision);
    }
}
