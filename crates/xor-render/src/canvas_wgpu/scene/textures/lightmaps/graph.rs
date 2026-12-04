//! 同一候选计划预付凭证、当前Ready owner和journal真实重放合并；不捏造分配身份。
use super::{
    owner::LightmapCache,
    plan::{Admission, LightmapGpuPlan},
};
use crate::{
    canvas_wgpu::{
        CanvasRenderError, resource_budget::ResourceLease, uploads::LightmapReplayWrite,
    },
    production::{LightmapGraphLayout, LightmapGraphTexture},
};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) fn facts(
    cache: Option<&LightmapCache>,
    future: Option<&LightmapGpuPlan>,
    replay: &[LightmapReplayWrite],
) -> Result<(Arc<LightmapGraphLayout>, Vec<ResourceLease>), CanvasRenderError> {
    let mut writes = Vec::new();
    let mut samples = Vec::new();
    let mut owners = Vec::new();
    for r in replay {
        if r.format != wgpu::TextureFormat::Rgba16Float || r.mip_count != 1 {
            return Err(invalid());
        }
        push(&mut writes, &mut owners, &r.lease, r.extent)?;
    }
    if let Some(plan) = future {
        for a in plan.owners.values() {
            match a {
                Admission::Ready(o) => push(
                    &mut samples,
                    &mut owners,
                    &o.lease,
                    [o.source.width(), o.source.height()],
                )?,
                Admission::New { source, lease } => {
                    let l = lease.as_ref().expect("联合预付后只有实际计划身份");
                    let e = [source.width(), source.height()];
                    push(&mut writes, &mut owners, l, e)?;
                    push(&mut samples, &mut owners, l, e)?;
                }
            }
        }
    } else if let Some(cache) = cache {
        for (_, _, o) in cache.bindings.values() {
            push(
                &mut samples,
                &mut owners,
                &o.lease,
                [o.source.width(), o.source.height()],
            )?;
        }
    }
    writes.sort_by_key(|r| r.allocation_id);
    samples.sort_by_key(|r| r.allocation_id);
    owners.sort_by_key(ResourceLease::id);
    let layout = LightmapGraphLayout::new(writes, samples).map_err(|_| invalid())?;
    Ok((Arc::new(layout), owners))
}
fn push(
    list: &mut Vec<LightmapGraphTexture>,
    owners: &mut Vec<ResourceLease>,
    lease: &ResourceLease,
    extent: [u32; 2],
) -> Result<(), CanvasRenderError> {
    let descriptor = LightmapGraphTexture {
        allocation_id: lease.id(),
        logical_bytes: lease.bytes(),
        extent,
    };
    if let Some(old) = list.iter().find(|r| r.allocation_id == lease.id()) {
        if *old != descriptor {
            return Err(invalid());
        }
    } else {
        list.push(descriptor);
    }
    if !owners.iter().any(|o| o.same_allocation(lease)) {
        owners.push(lease.clone());
    }
    Ok(())
}
fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidTextureResidency {
        texture_key: "<static-lightmap-graph>".into(),
        reason: "Lightmap图必须借真实同版Texture/Copy凭证",
    }
}
