//! 小规模稳定族目录；CSM以实际view分族，Single保留旧Legacy共享。
use super::{ShadowFamilyState, types::ShadowFamilyKey};
use crate::{
    canvas_wgpu::{CanvasRenderError, views::FrameViewsPlan},
    production::ShadowQuality,
};

pub(super) struct FamilyDescriptor {
    pub(super) key: ShadowFamilyKey,
    pub(super) representative: u32,
    pub(super) old: Option<usize>,
}
pub(super) fn prepare(
    state: &ShadowFamilyState,
    views: &FrameViewsPlan,
    quality: ShadowQuality,
    resolution: u32,
    cascades: u32,
) -> (Vec<FamilyDescriptor>, [Option<usize>; 16]) {
    let mut result = Vec::<FamilyDescriptor>::new();
    let mut mapping = [None; 16];
    for view in views.views() {
        let id = &views.requests()[view.output_slot as usize].id;
        let matches = |key: &ShadowFamilyKey| match key {
            ShadowFamilyKey::Disabled => quality == ShadowQuality::Disabled,
            ShadowFamilyKey::Legacy => {
                quality != ShadowQuality::Disabled && cascades == 1 && view.inherited_camera
            }
            ShadowFamilyKey::InheritedSlot(slot) => {
                quality != ShadowQuality::Disabled
                    && cascades > 1
                    && view.inherited_camera
                    && *slot == view.output_slot
            }
            ShadowFamilyKey::View(key) => {
                quality != ShadowQuality::Disabled
                    && !view.inherited_camera
                    && key.as_ref() == id.as_str()
            }
        };
        let family = result
            .iter()
            .position(|entry| matches(&entry.key))
            .unwrap_or_else(|| {
                let old = state.layouts.iter().position(|layout| {
                    matches(&layout.key)
                        && layout.resolution == resolution
                        && layout.cascade_count == cascades
                });
                let key = old
                    .map(|index| state.layouts[index].key.clone())
                    .unwrap_or_else(|| {
                        if quality == ShadowQuality::Disabled {
                            ShadowFamilyKey::Disabled
                        } else if !view.inherited_camera {
                            ShadowFamilyKey::View(id.as_str().into())
                        } else if cascades == 1 {
                            ShadowFamilyKey::Legacy
                        } else {
                            ShadowFamilyKey::InheritedSlot(view.output_slot)
                        }
                    });
                result.push(FamilyDescriptor {
                    key,
                    representative: view.output_slot,
                    old,
                });
                result.len() - 1
            });
        mapping[view.output_slot as usize] = Some(family);
    }
    (result, mapping)
}

pub(super) fn checked_add(a: u64, b: u64) -> Result<u64, CanvasRenderError> {
    a.checked_add(b)
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)
}
