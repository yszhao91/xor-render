//! 固定质量冷计划共用物理根；旧帧仍持原租约，恢复只允许本批根之间分享。
use super::super::super::{GpuTexture, resident::ResidentTextureLayout};
use super::super::{
    Revision, TexturePlanMode,
    physical::{ColdPhysicalIdentity, PhysicalSource},
};
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::AllocationIdentity};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash)]
enum CountedOwner {
    Current {
        identity: AllocationIdentity,
        id: u64,
    },
    Planned(ColdPhysicalIdentity),
    // 旧纯CPU合同只有修订，不拥有GPU资源；不捏造分配身份。
    RevisionOnly(String),
}

pub(super) struct PhysicalPlan<'a> {
    current: Option<&'a HashMap<String, GpuTexture>>,
    mode: TexturePlanMode,
    roots: HashMap<ColdPhysicalIdentity, PhysicalSource>,
    counted: HashSet<CountedOwner>,
    owners: HashMap<String, (CountedOwner, bool)>,
    pub(super) resource_count: u32,
    pub(super) mip_levels: u32,
}
impl<'a> PhysicalPlan<'a> {
    pub(super) fn new(
        current: Option<&'a HashMap<String, GpuTexture>>,
        mode: TexturePlanMode,
    ) -> Self {
        let mut roots = HashMap::new();
        if let Some(current) = current.filter(|_| mode == TexturePlanMode::Normal) {
            for texture in current.values() {
                if let Some(identity) = &texture.physical {
                    roots
                        .entry(identity.clone())
                        .or_insert_with(|| PhysicalSource::Ready {
                            texture: Box::new(texture.clone()),
                        });
                }
            }
        }
        Self {
            current,
            mode,
            roots,
            counted: HashSet::new(),
            owners: HashMap::new(),
            resource_count: 4,
            mip_levels: 4,
        }
    }
    pub(super) fn unchanged(
        &mut self,
        key: &str,
        revision: Revision,
        physical: &ColdPhysicalIdentity,
        old_revision: Option<&Revision>,
        layout: ResidentTextureLayout,
    ) -> Result<bool, CanvasRenderError> {
        if self.mode != TexturePlanMode::Normal || old_revision != Some(&revision) {
            return Ok(false);
        }
        let owner = if let Some(current) = self.current {
            let Some(texture) = current.get(key) else {
                return Ok(false);
            };
            if texture.physical.as_ref().is_some_and(|old| old != physical) {
                return Ok(false);
            }
            CountedOwner::Current {
                identity: texture.lease.allocation_identity(),
                id: texture.lease.id(),
            }
        } else {
            CountedOwner::RevisionOnly(key.into())
        };
        self.count(key, owner, layout)?;
        Ok(true)
    }
    pub(super) fn alias(
        &mut self,
        key: &str,
        physical: &ColdPhysicalIdentity,
        layout: ResidentTextureLayout,
    ) -> Result<Option<PhysicalSource>, CanvasRenderError> {
        let Some(source) = self.roots.get(physical).cloned() else {
            return Ok(None);
        };
        let owner = match &source {
            PhysicalSource::Ready { texture, .. } => CountedOwner::Current {
                identity: texture.lease.allocation_identity(),
                id: texture.lease.id(),
            },
            PhysicalSource::Planned(_) => CountedOwner::Planned(physical.clone()),
        };
        self.count(key, owner, layout)?;
        Ok(Some(source))
    }
    pub(super) fn upload(
        &mut self,
        key: &str,
        physical: ColdPhysicalIdentity,
        layout: ResidentTextureLayout,
    ) -> Result<(), CanvasRenderError> {
        self.roots
            .insert(physical.clone(), PhysicalSource::Planned(key.into()));
        self.count(key, CountedOwner::Planned(physical), layout)
    }
    pub(super) fn graph(
        &self,
        directory: &[super::super::super::TextureResidencyDescriptor],
    ) -> Result<super::super::graph::TexturePhysicalGraphPlan, CanvasRenderError> {
        let owners = self
            .owners
            .iter()
            .map(|(key, (owner, fresh))| {
                let allocation = match owner {
                    CountedOwner::Current { id, .. } => Some(*id),
                    _ => None,
                };
                (key.clone(), (owner.clone(), *fresh, allocation))
            })
            .collect();
        super::super::graph::from_owners(directory, &owners)
    }
    fn count(
        &mut self,
        key: &str,
        owner: CountedOwner,
        layout: ResidentTextureLayout,
    ) -> Result<(), CanvasRenderError> {
        let fresh = matches!(owner, CountedOwner::Planned(_));
        self.owners.insert(key.into(), (owner.clone(), fresh));
        if self.counted.insert(owner) {
            self.resource_count = self
                .resource_count
                .checked_add(1)
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            self.mip_levels = self
                .mip_levels
                .checked_add(layout.mip_count)
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
        }
        Ok(())
    }
}
