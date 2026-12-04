//! 只观察实际owner及配对凭证，不把可改写背景当不可变导出。
use super::super::SceneRenderer;
use crate::canvas_wgpu::resource_budget::ResourceLease;
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct GlassOwners {
    pub uniforms: [wgpu::Buffer; 2],
    pub backgrounds: Vec<[wgpu::Texture; 2]>,
    pub leases: Vec<ResourceLease>,
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn test_glass_owners(&self) -> Option<GlassOwners> {
        let u = self.glass.uniforms.as_ref()?;
        let d = self.glass.metric.as_ref()?;
        let mut leases = vec![u.lease.clone(), d.lease.clone()];
        let backgrounds = self
            .glass
            .views
            .iter()
            .map(|v| {
                leases.extend(v.background.leases.iter().cloned());
                [
                    v.background.color.clone(),
                    v.background.depth_view.texture().clone(),
                ]
            })
            .collect();
        Some(GlassOwners {
            uniforms: [u.buffer.clone(), d.buffer.clone()],
            backgrounds,
            leases,
        })
    }
}
