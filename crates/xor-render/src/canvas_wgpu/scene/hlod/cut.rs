//! 每逻辑视图的完整森林cut；只处理已验组根，不遍历三角形或全场景对象。
use super::{
    membership::HlodMembership,
    sources::{HlodSources, SourceUpdate},
};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{CanvasRenderError, scene::bounds::SceneAabb, views::FrameViewsPlan},
};
pub(super) type CutRow = [u32; 8];
pub(super) fn plan(
    membership: &HlodMembership,
    sources: Option<&HlodSources>,
    update: &SourceUpdate,
    views: &FrameViewsPlan,
    available: bool,
    mut bound: impl FnMut(usize) -> Option<SceneAabb>,
) -> Result<Vec<CutRow>, CanvasRenderError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(membership.groups.len())
        .map_err(|_| {
            super::error::map(crate::canvas_scene::CanvasHlodError::AllocationFailed(
                "逐view森林cut",
            ))
        })?;
    for (group, item) in membership.groups.iter().enumerate() {
        let eligible = sources.is_some_and(|sources| update.eligible(sources, group));
        let bounds = item.proxy.and_then(&mut bound);
        let mut selected = 0;
        let mut valid = 0;
        if available && eligible {
            for view in views.views() {
                // 内部TAA的effective ID/Motion不等于作者精确查询；真正public请求必须fine。
                if view.profile != RenderCanvasProfile::Game
                    || view.requested_auxiliary_outputs.object_id
                    || view.requested_auxiliary_outputs.motion_vectors
                {
                    continue;
                }
                let slot = view.output_slot;
                let Some(bounds) = bounds else {
                    continue;
                };
                let eye = view.camera.eye();
                if beyond(bounds, [eye.x, eye.y, eye.z], item.distance) {
                    selected |= 1 << slot;
                }
                valid |= 1 << slot;
            }
        }
        rows.push([
            item.parent.map_or(0, |p| p as u32 + 1),
            selected,
            valid,
            1,
            0,
            0,
            0,
            0,
        ]);
    }
    Ok(rows)
}
/// 最近AABB距离用f64求平方；接触/非有限/未知保留fine，不能clamp伪保证。
pub(super) fn beyond(bounds: SceneAabb, eye: [f32; 3], distance: f32) -> bool {
    if !eye
        .into_iter()
        .chain(bounds.minimum)
        .chain(bounds.maximum)
        .all(f32::is_finite)
        || !distance.is_finite()
        || distance <= 0.
        || (0..3).any(|i| bounds.minimum[i] > bounds.maximum[i])
    {
        return false;
    }
    let squared = (0..3)
        .map(|i| {
            let e = f64::from(eye[i]);
            let d = (f64::from(bounds.minimum[i]) - e)
                .max(e - f64::from(bounds.maximum[i]))
                .max(0.);
            d * d
        })
        .sum::<f64>();
    let threshold = f64::from(distance);
    squared > (threshold + threshold.max(1.) * 8. * f64::from(f32::EPSILON)).powi(2)
}
/// 与GPU同32层规则的独立CPU集合合同，也用于cut历史摘要。
#[cfg(test)]
pub(super) fn visible(rows: &[CutRow], role: u32, slot: u32) -> bool {
    if role == 0 {
        return true;
    }
    let proxy = role & (1 << 31) != 0;
    let group = (role & 65535).wrapping_sub(1) as usize;
    if rows.get(group).is_none() {
        return !proxy;
    }
    let mut chain = Some(group);
    let mut own = false;
    let mut ancestor = false;
    for depth in 0..32 {
        let Some(group) = chain else {
            return if proxy {
                own && !ancestor
            } else {
                !own && !ancestor
            };
        };
        let Some(row) = rows.get(group).filter(|r| {
            r[3] == 1
                && r[1] & !r[2] == 0
                && r[2] & !super::sources::VIEW_BITS == 0
                && r[4..].iter().all(|v| *v == 0)
        }) else {
            return !proxy;
        };
        let chosen = row[1] & (1 << slot) != 0;
        if depth == 0 {
            own = chosen;
        } else {
            ancestor |= chosen;
        }
        chain = (row[0] != 0).then(|| (row[0] - 1) as usize);
    }
    !proxy
}
pub(super) fn digest(rows: &[CutRow], slot: u32) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    if rows.iter().all(|r| r[1] & (1 << slot) == 0) {
        return [0; 32];
    }
    let mut hash = Sha256::new();
    hash.update(b"XOR_HLOD_CUT_1");
    for row in rows {
        hash.update([u8::from(row[1] & (1 << slot) != 0)]);
    }
    hash.finalize().into()
}
