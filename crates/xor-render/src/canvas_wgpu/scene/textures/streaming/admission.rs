//! 候选的完整三owner共原resident账本一次准入；失败只排队，不损坏旧版本。
use super::*;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError},
};
pub(super) struct CandidatePlan {
    pub key: String,
    pub source: Arc<Source>,
    pub tail: Tail,
    pub leases: Vec<ResourceLease>,
}
pub(super) fn admit(
    key: &str,
    source: &Arc<Source>,
    tail: &Tail,
    budget: &ResourceBudget,
) -> Result<Option<CandidatePlan>, CanvasRenderError> {
    let mut reservation = match budget.reserve(tail.total_bytes) {
        Ok(value) => value,
        Err(ResourceBudgetError::Capacity { .. }) => return Ok(None),
        Err(_) => return Err(CanvasRenderError::TextureResourceCapacityOverflow),
    };
    let mut leases = vec![
        reservation
            .lease(tail.layout.logical_bytes)
            .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?,
    ];
    if source.moments.is_some() {
        let plane_bytes = (tail.total_bytes - tail.layout.logical_bytes) / 2;
        for _ in 0..2 {
            leases.push(
                reservation
                    .lease(plane_bytes)
                    .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?,
            );
        }
    }
    assert_eq!(
        reservation.remaining_bytes(),
        0,
        "候选完整容量一次准入，别名不重复收取"
    );
    Ok(Some(CandidatePlan {
        key: key.into(),
        source: source.clone(),
        tail: tail.clone(),
        leases,
    }))
}
impl CandidatePlan {
    pub(super) fn create(self, device: &wgpu::Device) -> Candidate {
        let mut leases = self.leases.into_iter();
        let texture = super::super::allocation::create(
            device,
            "Xor Auto material texture candidate",
            self.tail.layout,
            self.tail.revision,
            leases.next().unwrap(),
        );
        let moments = self.source.moments.as_ref().map(|chain| {
            let descriptor = crate::production::MaterialGraphNormalMoment {
                texture_key: self.key,
                texture_revision: self.tail.revision.value,
                first_source_mip: self.tail.revision.first_source_mip,
                extent: self.tail.revision.extent,
                mip_count: self.tail.revision.mip_count as u32,
                moments_digest: chain.provenance.moments_digest,
            };
            let planes = std::array::from_fn(|_| {
                super::super::normal_moments::MomentTexture::create(
                    device,
                    descriptor.extent,
                    descriptor.mip_count,
                    leases.next().unwrap(),
                )
            });
            super::super::normal_moments::MomentPair {
                planes,
                revision: Some(super::super::normal_moments::MomentRevision {
                    descriptor,
                    flags: self.source.flags,
                }),
            }
        });
        assert!(leases.next().is_none());
        Candidate {
            owner: Arc::new(CandidateOwner {
                texture,
                moments,
                source: self.source,
            }),
            cursor: Cursor::default(),
            flight: None,
        }
    }
}
