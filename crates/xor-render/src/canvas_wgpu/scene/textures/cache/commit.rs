//! 消费完整准入的资源与暂存计划；旧命令仍持有的资源不会因替换提前退款。
use super::super::TextureCache;
use super::{TextureAction, TextureUpdatePlan};
use crate::{canvas_wgpu::uploads::FrameUploads, production::RenderAssetSnapshot};
mod upload;

impl TextureCache {
    /// 初始bank必须先消费同一个计划的四凭证，之后不再请求容量。
    pub(in crate::canvas_wgpu::scene) fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        assets: &RenderAssetSnapshot,
        mut plan: TextureUpdatePlan,
    ) {
        assert!(!plan.fallback_needed, "必须先消费默认纹理凭证创建bank");
        self.textures.retain(|key, _| plan.live.contains(key));
        self.rejected_assets = plan.rejected;
        for action in plan.actions {
            match action {
                TextureAction::Remove(key) => {
                    self.textures.remove(&key);
                }
                TextureAction::Alias {
                    key,
                    revision,
                    source,
                } => {
                    let mut texture = match source {
                        super::physical::PhysicalSource::Ready { texture, .. } => *texture,
                        super::physical::PhysicalSource::Planned(root) => self
                            .textures
                            .get(&root)
                            .expect("同批别名根必须已先提交")
                            .clone(),
                    };
                    texture.revision = revision;
                    self.textures.insert(key, texture);
                }
                TextureAction::Promote { key, owner } => {
                    self.textures.insert(key.clone(), owner.texture.clone());
                    if let Some(pair) = &owner.moments {
                        self.normal_moments.pairs.insert(key.clone(), pair.clone());
                    }
                    self.streaming
                        .active_sources
                        .insert(key.clone(), owner.source.clone());
                    self.streaming.candidates.remove(&key);
                }
                TextureAction::Upload {
                    index,
                    mips,
                    layout,
                    revision,
                    physical,
                } => {
                    let asset = &assets.textures[index];
                    let lease = plan
                        .reservation
                        .lease(layout.logical_bytes)
                        .expect("每张实际纹理容量已经整批准入");
                    let mut texture = super::super::allocation::create(
                        device,
                        &format!("Xor texture {}", asset.key),
                        layout,
                        revision,
                        lease,
                    );
                    texture.physical = Some(physical);
                    // TextureCopy持raw target；其日志和后继也必须持该目标的收费凭证。
                    uploads.retain_resource(texture.lease.clone());
                    upload::mips(
                        encoder,
                        uploads,
                        asset,
                        revision,
                        (&texture.texture, &texture.lease),
                        mips,
                    );
                    self.textures.insert(asset.key.clone(), texture);
                }
            }
        }
        if let Some(sources) = plan.streaming_sources {
            self.streaming.install_sources(sources);
        } else {
            self.streaming = Default::default();
            // 与计划一致，重复键只有最后一个来源生效。别名也要换成自身的来源，
            // 不延长已退出目录的旧分配寿命。失败计划不会到达这个提交点。
            for asset in assets.textures.iter().rev() {
                if !plan.live.remove(&asset.key) {
                    continue;
                }
                let Some(texture) = self.textures.get_mut(&asset.key) else {
                    continue;
                };
                if texture.physical.is_some()
                    && !texture
                        .mip_sources
                        .as_ref()
                        .is_some_and(|s| s.matches(asset, texture.revision))
                {
                    texture.mip_sources =
                        super::physical::MipSources::bind(asset, texture.revision);
                }
            }
        }
        self.normal_moments.commit(
            device,
            encoder,
            uploads,
            plan.normal_moments,
            &mut plan.reservation,
        );
        debug_assert_eq!(plan.reservation.remaining_bytes(), 0);
        drop(plan.reservation);
        self.residency_directory = plan.residency_directory;
        self.encoding_decisions = plan.encoding_decisions;
        self.refresh_stats();
        // 本计划只覆盖材质纹理/bank/法线矩；HDR Lightmap由同账本的后继事务发布。
        // 聚合resident_stats还含旧Lightmap，不能拿来验证本次局部计划。
        let actual = self.stats;
        debug_assert_eq!(actual.resource_count, plan.expected_resource_count);
        debug_assert_eq!(actual.mip_levels, plan.expected_mip_levels);
    }
}
