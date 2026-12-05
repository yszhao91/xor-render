//! 配对实际GPU owner与原计费票据；八个真实账本包含独立M1域。
use super::*;
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};

pub(super) struct Ledgers(Vec<(&'static str, ResourceBudget)>);
impl Ledgers {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let scene = &renderer.scene;
        Self(vec![
            ("geometry", scene.geometry_pages.budget().clone()),
            ("textures", scene.resident_texture_budget.clone()),
            (
                "object_material_sampling",
                scene.instance_buffers.resource_budget().clone(),
            ),
            ("visibility_caster_count", scene.visibility_budget.clone()),
            ("lod_count", scene.lod_budget.clone()),
            ("target_uniform_shadow", scene.target_budget.clone()),
            ("local_lighting", scene.local_lighting.budget.clone()),
            ("m1", scene.occlusion.test_budget()),
        ])
    }

    pub(super) fn used(&self) -> Vec<u64> {
        self.0
            .iter()
            .map(|(_, budget)| budget.used_bytes())
            .collect()
    }

    pub(super) fn save(&self, label: &str) {
        f::json(
            label,
            serde_json::json!({"actual_ledgers":self.0.iter().map(|(name,budget)|
            serde_json::json!({"name":name,"used":budget.used_bytes(),"limit":budget.limit_bytes()})).collect::<Vec<_>>() }),
        );
    }

    pub(super) fn held(&self, seven_bytes: u64) {
        assert!(self.0[3].1.used_bytes() >= seven_bytes);
    }

    pub(super) fn zero(&self) {
        for (name, budget) in &self.0 {
            assert_eq!(
                budget.used_bytes(),
                0,
                "最后owner/命令退出后原{name}账号归零"
            );
        }
    }
}

pub(super) fn geometry(renderer: &WgpuCanvasRenderer) -> Vec<(wgpu::Buffer, ResourceLease)> {
    renderer
        .scene
        .geometry_pages
        .test_pages()
        .into_iter()
        .flatten()
        .collect()
}

pub(super) struct Casters(pub(super) Vec<(wgpu::Buffer, ResourceLease)>);
impl Casters {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let owners = renderer
            .scene
            .shadow_casters
            .as_ref()
            .unwrap()
            .test_resources();
        assert_eq!(owners.len(), 7);
        assert!(owners
            .iter()
            .all(|(buffer, lease)| buffer.size() == lease.bytes()));
        Self(owners)
    }

    pub(super) fn bytes(&self) -> u64 {
        self.0.iter().map(|(buffer, _)| buffer.size()).sum()
    }

    pub(super) fn same(&self, renderer: &WgpuCanvasRenderer) {
        for ((buffer, lease), (now, current)) in self.0.iter().zip(Self::new(renderer).0) {
            assert_eq!(buffer, &now);
            assert!(lease.same_allocation(&current));
        }
    }

    pub(super) fn replaced(&self, renderer: &WgpuCanvasRenderer) {
        for ((buffer, lease), (now, current)) in self.0.iter().zip(Self::new(renderer).0) {
            assert_ne!(buffer, &now);
            assert!(!lease.same_allocation(&current));
        }
    }

    pub(super) fn read(&self, ctx: &Arc<GpuContext>, label: &str) -> Vec<u32> {
        let mut words = Vec::new();
        let mut offsets = Vec::new();
        for (buffer, lease) in &self.0 {
            offsets.push(serde_json::json!({"word_offset":words.len(),"bytes":buffer.size(),"lease":lease.id()}));
            words.extend(super::super::visibility::read_buffer(
                ctx.device(),
                ctx.queue(),
                buffer,
                0,
                buffer.size(),
            ));
        }
        super::super::image::save(label, "u32le", bytemuck::cast_slice(&words));
        f::json(
            label,
            serde_json::json!({"roles":["Params","Catalog","Stages","Scratch","Visible","Args","Bases"],
            "actual_buffers":offsets,"current_seven_bytes":self.bytes(),"source":"真实Buffer完整连续原件；票据并行持有"}),
        );
        words
    }
}
