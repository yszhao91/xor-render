//! CSM实际两Uniform角色与单allocation多层阴影合同；不拥有GPU对象。
mod access;
mod api;
#[cfg(test)]
mod tests;
use super::{
    ProductionGraphError, ProductionRendererConfig, ShadowCasterGraphLayout, ShadowGraphFamily,
};
pub(super) use access::import;

/// 同target账本的一个实际Buffer；stride描述descriptor容量，不是Copy字节。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShadowCsmGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub stride: u64,
}
/// 空表示本帧Single/NoRender；有效CSM必须具备同次实际F/K与两角色。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShadowCsmGraphLayout {
    pub family_count: u32,
    pub cascade_count: u32,
    pub params: Option<ShadowCsmGraphBuffer>,
    pub selectors: Option<ShadowCsmGraphBuffer>,
}
impl ShadowCsmGraphLayout {
    /// 只有真实非空族目录才执行CSM资源访问，不从requested开关推导。
    pub fn enabled(&self) -> bool {
        self.family_count != 0
    }
    pub(super) fn validate(
        &self,
        config: ProductionRendererConfig,
        families: &[ShadowGraphFamily],
        casters: &ShadowCasterGraphLayout,
    ) -> Result<(), ProductionGraphError> {
        let valid = if !self.enabled() {
            self.cascade_count == 0
                && self.params.is_none()
                && self.selectors.is_none()
                && families.iter().all(|f| f.cascade_count == 1)
        } else {
            let k = self.cascade_count;
            let owners = families
                .iter()
                .map(|f| f.allocation_id)
                .collect::<std::collections::HashSet<_>>();
            match (&self.params, &self.selectors) {
                (Some(p), Some(s)) => {
                    config.uses_shadow_cascades()
                        && self.family_count <= 16
                        && self.family_count as usize == families.len()
                        && k == config.shadow_cascade_count()
                        && families.iter().all(|f| f.cascade_count == k)
                        && (!casters.enabled()
                            || (casters.family_count == self.family_count
                                && casters.cascade_count == k))
                        && p.allocation_id != 0
                        && s.allocation_id != 0
                        && p.allocation_id != s.allocation_id
                        && !owners.contains(&p.allocation_id)
                        && !owners.contains(&s.allocation_id)
                        && p.stride >= 400
                        && p.stride.is_multiple_of(16)
                        && s.stride >= 16
                        && s.stride.is_multiple_of(16)
                        && p.stride.checked_mul(u64::from(self.family_count))
                            == Some(p.logical_bytes)
                        && s.stride.checked_mul(u64::from(k)) == Some(s.logical_bytes)
                }
                _ => false,
            }
        };
        if valid {
            Ok(())
        } else {
            Err(ProductionGraphError::InvalidGraph(
                "CSM必须匹配同次真实array层数/族与400B参数、16Bselector实际容量".into(),
            ))
        }
    }
}
