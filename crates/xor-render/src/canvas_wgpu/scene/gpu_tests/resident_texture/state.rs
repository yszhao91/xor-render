//! 拒绝保持GPU句柄/绑定/CPU缓存；任何跨owner观察纹理/BG均配对资源票据。
use super::{support::*, *};

pub(in crate::canvas_wgpu::scene::gpu_tests) struct HeldState {
    cpu: super::super::asset_admission::Snapshot,
    buffers: Vec<wgpu::Buffer>,
    bindings: Vec<wgpu::BindGroup>,
    texture: TextureOwner,
    bank: [TextureOwner; 4],
    dirty: (bool, bool, bool),
    local_id: u64,
    scope_reset: bool,
}

impl HeldState {
    pub(in crate::canvas_wgpu::scene::gpu_tests) fn capture(renderer: &WgpuCanvasRenderer) -> Self {
        Self {
            cpu: super::super::asset_admission::snapshot(renderer),
            buffers: super::super::asset_admission::object_buffers(renderer),
            bindings: super::super::asset_admission::material_bindings(renderer),
            texture: owner(renderer, "paint"),
            bank: bank(renderer),
            dirty: (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty,
            ),
            local_id: renderer.scene.local_lighting.table.lease.id(),
            scope_reset: renderer.scene.instance_buffers.scope_reset_pending(),
        }
    }

    pub(in crate::canvas_wgpu::scene::gpu_tests) fn assert_unchanged(
        &self,
        renderer: &WgpuCanvasRenderer,
    ) {
        assert_eq!(super::super::asset_admission::snapshot(renderer), self.cpu);
        assert_eq!(
            super::super::asset_admission::object_buffers(renderer),
            self.buffers
        );
        assert_eq!(
            super::super::asset_admission::material_bindings(renderer),
            self.bindings
        );
        let current = owner(renderer, "paint");
        assert_eq!(current.0, self.texture.0);
        assert!(current.1.same_allocation(&self.texture.1));
        for (actual, prior) in bank(renderer).iter().zip(&self.bank) {
            assert_eq!(actual.0, prior.0);
            assert!(actual.1.same_allocation(&prior.1));
        }
        assert_eq!(
            (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty
            ),
            self.dirty
        );
        assert_eq!(
            renderer.scene.local_lighting.table.lease.id(),
            self.local_id
        );
        assert_eq!(
            renderer.scene.instance_buffers.scope_reset_pending(),
            self.scope_reset
        );
    }
}
