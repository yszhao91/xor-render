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

/// 每层互斥。只有历史已提交且惟一变化为风姿态才允许保留矩形之外的深度。
#[derive(Default, Debug, Clone, Copy)]
pub(in crate::canvas_wgpu::scene) struct LayerReuse {
    pub unchanged: u32,
    pub wind_only: u32,
    /// 逐层记录，槽号相同余数只会多投影。无配方数量上限。
    pub changed_recipes: [u64; 32],
}
impl ShadowCacheSignature {
    #[cfg(test)]
    pub(super) fn matching_layers(&self, old: &Self) -> u32 {
        self.reuse_plan(old).unchanged
    }

    /// 物理层顺序由同一分配的 layout 冻结，族或其它全局输入变化时全部重画。
    pub(super) fn reuse_plan(&self, old: &Self) -> LayerReuse {
        if self.layers.len() != old.layers.len() || self.layers.len() > 32 {
            return LayerReuse::default();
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
            return LayerReuse::default();
        }
        self.layers.iter().zip(&old.layers).enumerate().fold(
            LayerReuse::default(),
            |mut plan, (i, (a, b))| {
                if a == b {
                    plan.unchanged |= 1 << i;
                } else if a.matrix.is_some()
                    && a.matrix == b.matrix
                    && a.receiver == b.receiver
                    && a.footprint == b.footprint
                    && a.caster_mask == b.caster_mask
                    && a.camera_mask == b.camera_mask
                    && a.wind
                        .as_ref()
                        .zip(b.wind.as_ref())
                        .is_some_and(|(new, old)| {
                            new.entries.len() == old.entries.len()
                                && new
                                    .entries
                                    .iter()
                                    .zip(old.entries.iter())
                                    .all(|(x, y)| x.0 == y.0)
                        })
                {
                    plan.wind_only |= 1 << i;
                    let new = a.wind.as_ref().unwrap();
                    let old = b.wind.as_ref().unwrap();
                    if new.direction != old.direction {
                        plan.changed_recipes[i] = u64::MAX;
                    } else {
                        for (slot, (x, y)) in new.entries.iter().zip(old.entries.iter()).enumerate()
                        {
                            if x.1.to_bits() != y.1.to_bits() {
                                plan.changed_recipes[i] |= 1 << (slot % 64);
                            }
                        }
                    }
                }
                plan
            },
        )
    }
}

impl ShadowCacheOwner {
    pub(in crate::canvas_wgpu::scene) fn reusable_layers(
        &self,
        new: &ShadowCacheSignature,
    ) -> LayerReuse {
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
            .map_or_else(LayerReuse::default, |old| new.reuse_plan(old))
    }
}
