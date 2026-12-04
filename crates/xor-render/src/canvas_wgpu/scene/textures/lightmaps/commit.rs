//! 全计划准入后单次提交；NoRender由父门保旧目录，取消依赖原真实journal重放。
use super::{
    owner::{LightmapCache, LightmapOwner},
    plan::{Admission, LightmapGpuPlan},
};
use crate::canvas_wgpu::uploads::FrameUploads;
use std::{collections::HashMap, sync::Arc};
impl LightmapCache {
    pub(in crate::canvas_wgpu::scene) fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: LightmapGpuPlan,
    ) {
        let mut owners = HashMap::new();
        for (digest, admission) in plan.owners {
            let owner = match admission {
                Admission::Ready(owner) => owner,
                Admission::New { source, lease } => {
                    let owner = Arc::new(LightmapOwner::new(
                        device,
                        source,
                        lease.expect("完整Lightmap联合预付凭证"),
                    ));
                    uploads.retain_resource(owner.lease.clone());
                    uploads.write_lightmap(
                        encoder,
                        &owner.texture,
                        owner.source.rgba16f_le(),
                        [owner.source.width(), owner.source.height()],
                    );
                    owner
                }
            };
            owners.insert(digest, owner);
        }
        self.capacity_bytes = owners.values().map(|o| o.lease.bytes()).sum();
        self.resource_count = owners.len() as u32;
        self.bindings = plan
            .bindings
            .into_iter()
            .map(|(key, rev, d)| {
                let owner = owners[&d].clone();
                (key, (rev, d, owner))
            })
            .collect();
    }
}
