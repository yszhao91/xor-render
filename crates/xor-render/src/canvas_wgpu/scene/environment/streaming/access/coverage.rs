//! 无重叠目标矩形面积恰覆盖子资源时，才给读取初始化证明。
use super::types::{AccessRole, InitializationProof, ResourceAccess};
use crate::{
    AccessMode,
    canvas_wgpu::{CanvasRenderError, scene::environment::layout::capacity_overflow},
};
use std::collections::BTreeMap;

struct Coverage {
    full: [u32; 2],
    area: u64,
    last: usize,
    tiles: Vec<([u32; 2], [u32; 2])>,
}

pub(super) struct Builder {
    pub(super) accesses: Vec<ResourceAccess>,
    coverage: BTreeMap<(AccessRole, u32, Option<u32>), Coverage>,
    pub(super) start: usize,
}

impl Builder {
    pub(super) fn new(start: usize) -> Self {
        Self {
            accesses: Vec::new(),
            coverage: BTreeMap::new(),
            start,
        }
    }

    pub(super) fn read(
        &mut self,
        role: AccessRole,
        mip: u32,
        face: Option<u32>,
        full: [u32; 2],
        index: usize,
    ) -> Result<(), CanvasRenderError> {
        let proof = if role == AccessRole::Panorama {
            InitializationProof::CompletedPrefix
        } else {
            let domain = self
                .coverage
                .get(&(role, mip, face))
                .ok_or_else(|| invalid("环境读取尚未初始化的子资源"))?;
            if domain.full != full || domain.area != area(full)? {
                return Err(invalid("环境读取的面/mip/grid仍有未初始化区域"));
            }
            if domain.last < self.start {
                InitializationProof::CompletedPrefix
            } else {
                InitializationProof::EarlierInBatch
            }
        };
        self.push(ResourceAccess {
            role,
            recipe_index: Some(index),
            mip,
            face,
            origin: [0; 2],
            extent: full,
            mode: AccessMode::Read,
            initialized_by: Some(proof),
        });
        Ok(())
    }

    pub(super) fn push(&mut self, access: ResourceAccess) {
        if access.recipe_index.is_some_and(|index| index >= self.start) {
            self.accesses.push(access);
        }
    }

    pub(super) fn write(
        &mut self,
        access: ResourceAccess,
        full: [u32; 2],
        index: usize,
    ) -> Result<(), CanvasRenderError> {
        let domain = self
            .coverage
            .entry((access.role, access.mip, access.face))
            .or_insert_with(|| Coverage {
                full,
                area: 0,
                last: index,
                tiles: Vec::new(),
            });
        if domain.full != full
            || domain
                .tiles
                .iter()
                .any(|&(origin, extent)| overlaps(origin, extent, access.origin, access.extent))
        {
            return Err(invalid("环境recipe目标区域重复或布局不一致"));
        }
        domain.area = domain
            .area
            .checked_add(area(access.extent)?)
            .ok_or_else(capacity_overflow)?;
        domain.last = index;
        domain.tiles.push((access.origin, access.extent));
        self.push(access);
        Ok(())
    }
}

pub(super) fn area(extent: [u32; 2]) -> Result<u64, CanvasRenderError> {
    u64::from(extent[0])
        .checked_mul(u64::from(extent[1]))
        .ok_or_else(capacity_overflow)
}

fn overlaps(a: [u32; 2], ae: [u32; 2], b: [u32; 2], be: [u32; 2]) -> bool {
    (0..2).all(|axis| {
        u64::from(a[axis]) < u64::from(b[axis]) + u64::from(be[axis])
            && u64::from(b[axis]) < u64::from(a[axis]) + u64::from(ae[axis])
    })
}

pub(super) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidEnvironment { reason }
}
