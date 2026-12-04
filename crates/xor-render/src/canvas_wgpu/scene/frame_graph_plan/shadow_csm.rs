//! 未来图布局只借准入owner；缓存保留真实Buffer与同allocation票据。
use super::super::{
    shadow_cascades::uniforms::{ShadowUniformBindingSnapshot, ShadowUniformLayoutRef},
    shadow_families::{ShadowFamiliesPlan, ShadowFamilyState},
};
use crate::production::{ShadowCsmGraphBuffer, ShadowCsmGraphLayout};
use std::sync::Arc;

pub(super) fn planned_layout(
    plan: &ShadowFamiliesPlan,
    current: &Arc<ShadowCsmGraphLayout>,
) -> Arc<ShadowCsmGraphLayout> {
    let layout = match (plan.csm_uniform_layout(), plan.selector_uniform_layout()) {
        (Some(params), Some(selectors)) => ShadowCsmGraphLayout {
            family_count: params.rows(),
            cascade_count: selectors.rows(),
            params: Some(buffer(&params)),
            selectors: Some(buffer(&selectors)),
        },
        (None, None) => ShadowCsmGraphLayout::default(),
        _ => unreachable!("CSM两角色必须整批准入"),
    };
    if current.as_ref() == &layout {
        current.clone()
    } else {
        Arc::new(layout)
    }
}
fn buffer(owner: &ShadowUniformLayoutRef<'_>) -> ShadowCsmGraphBuffer {
    ShadowCsmGraphBuffer {
        allocation_id: owner.lease().id(),
        logical_bytes: owner.capacity_bytes(),
        stride: owner.stride(),
    }
}
pub(super) fn retain_current_owners(
    state: &ShadowFamilyState,
    layout: &ShadowCsmGraphLayout,
) -> Option<[ShadowUniformBindingSnapshot; 2]> {
    if !layout.enabled() {
        return None;
    }
    let owners = [
        state
            .csm_uniform_ref(0)
            .expect("参数owner必须已提交")
            .snapshot(),
        state
            .selector_uniform_ref(0)
            .expect("selector owner必须已提交")
            .snapshot(),
    ];
    assert!(
        owners_match(&Some(owners.clone()), layout),
        "图与GPU owner必须属于同次准入"
    );
    Some(owners)
}
pub(super) fn owners_match(
    owners: &Option<[ShadowUniformBindingSnapshot; 2]>,
    layout: &ShadowCsmGraphLayout,
) -> bool {
    match (owners, &layout.params, &layout.selectors) {
        (Some(o), Some(p), Some(s)) => {
            layout.enabled()
                && o[0].lease().id() == p.allocation_id
                && o[1].lease().id() == s.allocation_id
        }
        (None, None, None) => !layout.enabled(),
        _ => false,
    }
}
