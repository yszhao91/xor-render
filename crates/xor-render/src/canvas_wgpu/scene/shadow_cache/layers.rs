//! 按实际阴影层和已提交姿态复用。只读上一提交的深度，不建立第二套阴影纹理。
use super::{ShadowCacheOwner, ShadowCacheSignature};
use std::sync::Arc;

/// 复用顶点风动已经生成的配方键、弯曲系数和可选世界风向，不以相机速度代替投影姿态。
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene) struct WindPose {
    pub direction: Option<[u32; 2]>,
    pub entries: Arc<[([u32; 7], f32)]>,
}

impl PartialEq for WindPose {
    fn eq(&self, other: &Self) -> bool {
        self.direction == other.direction
            && (Arc::ptr_eq(&self.entries, &other.entries)
                || (self.entries.len() == other.entries.len()
                    && self
                        .entries
                        .iter()
                        .zip(other.entries.iter())
                        .all(|((ka, a), (kb, b))| ka == kb && a.to_bits() == b.to_bits())))
    }
}
impl Eq for WindPose {}

impl ShadowCacheSignature {
    /// 物理层顺序由同一分配的 layout 冻结，族或其它全局输入变化时全部重画。
    pub(super) fn matching_layers(&self, old: &Self) -> u32 {
        if self.layers.len() != old.layers.len() || self.layers.len() > 32 {
            return 0;
        }
        // 穷举字段，新增签名域时必须决定它是否逐层失效。热路径不克隆 String、层表或风快照。
        macro_rules! global_eq {
            ($($field:ident),+) => {{
                let Self { $($field,)+ layers:_ } = self;
                $($field == &old.$field)&&+
            }};
        }
        if !global_eq!(
            scene_revision,
            asset_revision,
            texture_revision,
            texture_residency_revision,
            world_origin,
            family_key,
            family_slot,
            target_allocation,
            resolution,
            cascade_count,
            shadow_depth_bias,
            view_id,
            view_slot,
            view_rect,
            camera_cut_revision,
            camera_mask,
            camera_view_projection,
            lod_active,
            hlod_cut
        ) {
            return 0;
        }
        self.layers
            .iter()
            .zip(&old.layers)
            .enumerate()
            .fold(0, |mask, (i, (a, b))| mask | (u32::from(a == b) << i))
    }
}

impl ShadowCacheOwner {
    pub(in crate::canvas_wgpu::scene) fn reusable_layers(&self, new: &ShadowCacheSignature) -> u32 {
        let submitted = self
            .submitted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        submitted
            .signatures
            .iter()
            .find(|old| {
                old.target_allocation == new.target_allocation && old.family_slot == new.family_slot
            })
            .map_or(0, |old| new.matching_layers(old))
    }
}
