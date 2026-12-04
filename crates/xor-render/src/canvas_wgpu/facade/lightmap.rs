//! 唯一作者源的冷证明缓存；稀疏更新只查已付费静态成员，绝不从局部重建世界源。
use crate::{
    canvas_scene::{capture_lightmap_bake_source, CanvasSceneSnapshot},
    canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError, WgpuCanvasRenderer},
    production::RenderAssetSnapshot,
};
use xor_asset::LightmapBakeSourceProof;

#[derive(Default)]
pub(in crate::canvas_wgpu) struct LightmapSourceCache {
    pub(in crate::canvas_wgpu) proof: Option<LightmapBakeSourceProof>,
    members: Vec<bool>,
    _lease: Option<ResourceLease>,
    cold_pending: bool,
}
impl LightmapSourceCache {
    /// 成员索引与当前对象目录同版，动态对象和纯交互字段不退休静态证明。
    pub(in crate::canvas_wgpu) fn invalidate_member(&mut self, index: usize, changed: bool) {
        if changed && self.members.get(index).copied().unwrap_or(false) {
            self.proof = None;
            self.cold_pending = false;
        }
    }
    pub(in crate::canvas_wgpu) fn invalidate_cold(&mut self, world: bool) {
        self.proof = None;
        self.cold_pending = !world;
    }
}

impl WgpuCanvasRenderer {
    /// 只在真正冷作者发布时扫描来源。关闭能力保持旧场景零目录/零票据。
    pub(in crate::canvas_wgpu) fn plan_lightmap_source<C: Copy + Into<f64>>(
        &self,
        source: &CanvasSceneSnapshot<C>,
        assets: &RenderAssetSnapshot,
    ) -> Result<LightmapSourceCache, CanvasRenderError> {
        if !source.objects.iter().any(|o| o.lightmap.is_some()) {
            return Ok(LightmapSourceCache::default());
        }
        // 来源未Ready或不适用于静态烘焙时继续原环境；不能让整个App丢失画面。
        // 下一次真实Full/资产发布会重捕获，本次None只能获得明确Stale资格。
        let captured = capture_lightmap_bake_source(source, assets).ok();
        let count = source.objects.len();
        // 冷目录在分配前从原Visibility域预留，实际容量也必须完整获准。
        let mut reservation = self.scene.reserve_lightmap_source_metadata(count as u64)?;
        let mut members = Vec::new();
        members
            .try_reserve_exact(count)
            .map_err(|_| CanvasRenderError::InvalidLightmap {
                reason: "静态光照成员目录分配失败".into(),
            })?;
        if members.capacity() != count {
            return Err(CanvasRenderError::InvalidLightmap {
                reason: "静态光照成员实际容量与已准入目录不符".into(),
            });
        }
        members.extend(source.objects.iter().map(|object| {
            captured
                .as_ref()
                .is_some_and(|c| c.static_object_ids.binary_search(&object.id).is_ok())
        }));
        let lease = reservation
            .lease(members.capacity() as u64)
            .map_err(|error| CanvasRenderError::InvalidLightmap {
                reason: format!("静态光照成员费用移交失败：{error:?}"),
            })?;
        Ok(LightmapSourceCache {
            proof: captured.map(|c| c.proof),
            members,
            _lease: Some(lease),
            cold_pending: false,
        })
    }

    /// 无实际视图不消费dirty；世界缓存只接受先前f64入口已经接受的证明。
    pub(in crate::canvas_wgpu) fn refresh_local_lightmap_source(
        &mut self,
        has_renderable_views: bool,
    ) -> Result<(), CanvasRenderError> {
        if has_renderable_views && self.lightmap_source.cold_pending && !self.world_source_active {
            let next = self.plan_lightmap_source(&self.scene_snapshot, &self.asset_snapshot)?;
            self.lightmap_source = next;
        }
        Ok(())
    }

    /// Full本身是冷入口，但相机/选择/hover和拾取元数据不要求再哈希资产像素。
    pub(in crate::canvas_wgpu) fn update_lightmap_source_for_local_scene(
        &mut self,
        next: &CanvasSceneSnapshot,
    ) {
        let previous = &self.scene_snapshot;
        let changed =
            !previous.same_baked_lighting(next)
                || previous.objects.len() != next.objects.len()
                || previous.objects.iter().zip(&next.objects).enumerate().any(
                    |(index, (old, new))| {
                        let eligibility = old.id != new.id
                            || old.mesh_asset != new.mesh_asset
                            || old.shape != new.shape
                            || old.visible != new.visible
                            || old.renderable != new.renderable
                            || old.cast_shadows != new.cast_shadows
                            || old.shadow_caster_policy != new.shadow_caster_policy;
                        let static_member = self
                            .lightmap_source
                            .members
                            .get(index)
                            .copied()
                            .unwrap_or(true);
                        eligibility
                            || (static_member
                                && (old.position != new.position
                                    || old.rotation_degrees != new.rotation_degrees
                                    || old.scale != new.scale
                                    || old.layers != new.layers
                                    || old.lighting_layers != new.lighting_layers
                                    || old.material != new.material))
                    },
                );
        let declared = next.objects.iter().any(|o| o.lightmap.is_some());
        if !declared {
            self.lightmap_source = LightmapSourceCache::default();
        } else if changed
            || self.lightmap_source.members.len() != next.objects.len()
            || self.world_source_active
        {
            self.lightmap_source.invalidate_cold(false);
        }
    }
}
