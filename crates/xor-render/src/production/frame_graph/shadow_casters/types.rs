//! 真实族与级联route分离；七个实际票据描述原共享账本。
use super::super::ProductionGraphError;

/// 每种角色必须对应一次真实分配，descriptor费用沿原可见性账本。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShadowCasterGraphRole {
    Params,
    Catalog,
    ScanStages,
    Scratch,
    Visible,
    Indirect,
    Bases,
}

/// allocation_id由原ResourceLease生成；不是人工序号或驱动VRAM数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShadowCasterGraphBuffer {
    pub role: ShadowCasterGraphRole,
    pub allocation_id: u64,
    pub logical_bytes: u64,
}

/// 空目录表示本帧direct/NoRender；非空必须是联合准入后的七个真实缓冲。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShadowCasterGraphLayout {
    pub family_count: u32,
    pub cascade_count: u32,
    pub route_count: u32,
    pub buffers: Vec<ShadowCasterGraphBuffer>,
}

impl ShadowCasterGraphLayout {
    pub fn enabled(&self) -> bool {
        self.family_count != 0
    }
    pub(in crate::production::frame_graph) fn validate(
        &self,
        shadows_enabled: bool,
    ) -> Result<(), ProductionGraphError> {
        use ShadowCasterGraphRole::*;
        let expected = [
            Params, Catalog, ScanStages, Scratch, Visible, Indirect, Bases,
        ];
        let mut roles = std::collections::HashSet::new();
        let mut owners = std::collections::HashSet::new();
        let valid = if self.enabled() {
            shadows_enabled
                && self.family_count <= 16
                && matches!(self.cascade_count, 1 | 2 | 4)
                && self.route_count == self.family_count * self.cascade_count
                && self.route_count <= 64
                && self.buffers.len() == expected.len()
                && self.buffers.iter().all(|b| {
                    b.allocation_id != 0
                        && b.logical_bytes != 0
                        && roles.insert(b.role)
                        && owners.insert(b.allocation_id)
                })
                && expected.iter().all(|r| roles.contains(r))
        } else {
            self.cascade_count == 0 && self.route_count == 0 && self.buffers.is_empty()
        };
        if !valid {
            return Err(ProductionGraphError::InvalidGraph(
                "独立阴影caster必须是1..=16族和七个独立实际缓冲；禁用须空目录".into(),
            ));
        }
        Ok(())
    }
}
