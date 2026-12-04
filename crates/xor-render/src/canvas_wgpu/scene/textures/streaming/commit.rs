//! 共同帧准入后才创建候选/录Copy；Scene质量发布仍由原事务单独完成。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploads;
impl super::super::TextureCache {
    pub(in crate::canvas_wgpu::scene) fn commit_streaming(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        mut plan: TextureStreamingPlan,
    ) {
        if plan.geometry.is_none() {
            // NoRender/新源安装帧没有候选动作，不能把旧排队或尚在途的工作标为完成。
            self.streaming.stats.new_padded_copy_bytes = 0;
            self.streaming.stats.replayed_copy_bytes = 0;
            return;
        }
        // 已过时的尾不能在相机回近后被错误晋升；旧命令仍由原配对票据保留收费。
        self.streaming.candidates.retain(|key, c| {
            plan.targets
                .get(key)
                .is_some_and(|first| *first == c.owner.texture.revision.first_source_mip)
        });
        if let Some(candidate) = plan.new_candidate.take() {
            let key = candidate.key.clone();
            self.streaming
                .candidates
                .insert(key, candidate.create(device));
        }
        if let Some(chunk) = plan.chunk {
            let candidate = self
                .streaming
                .candidates
                .get_mut(&chunk.key)
                .expect("同次纯计划选中的唯一候选");
            let tail = candidate
                .owner
                .source
                .tails
                .iter()
                .find(|t| t.revision == candidate.owner.texture.revision)
                .expect("合法同源完整尾");
            let (texture, target_lease) = if chunk.cursor.plane == 0 {
                (
                    &candidate.owner.texture.texture,
                    &candidate.owner.texture.lease,
                )
            } else {
                let plane =
                    &candidate.owner.moments.as_ref().unwrap().planes[chunk.cursor.plane - 1];
                (&plane.texture, &plane.lease)
            };
            let data = rows::data(&candidate.owner.source, tail, chunk.cursor);
            for write in &plan.writes {
                uploads.retain_resource(write.lease.clone());
            }
            let receipt = uploads.write_streaming_texture_rows(
                encoder,
                (texture, target_lease),
                chunk.cursor.mip as u32,
                &data[chunk.source_range],
                chunk.extent,
                chunk.origin_y,
            );
            candidate.cursor = chunk.cursor;
            candidate.flight = Some(InFlight {
                receipt,
                next: chunk.next,
            });
        }
        if let Some(geometry) = plan.geometry {
            self.streaming.geometry = Some(geometry);
            self.streaming.stability = plan.stability;
        }
        plan.stats.pending_candidates = self.streaming.candidates.len() as u32;
        plan.stats.ready_candidates = self
            .streaming
            .candidates
            .values()
            .filter(|c| c.ready())
            .count() as u32;
        plan.stats.candidate_bytes = self
            .streaming
            .candidates
            .values()
            .map(|c| {
                c.owner.texture.lease.bytes()
                    + c.owner
                        .moments
                        .as_ref()
                        .map_or(0, |p| p.planes.iter().map(|p| p.lease.bytes()).sum::<u64>())
            })
            .sum();
        self.streaming.stats = plan.stats;
    }
}
