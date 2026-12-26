//! 当前帧尾实际捕获与提交参与者装配；不在业务阶段发布previous权威。
use super::{capture, participant::TemporalParticipant, snapshot::PendingFrame};
use crate::canvas_wgpu::scene::SceneRenderer;
use crate::production::RenderWorkStats;
use std::sync::Arc;

impl SceneRenderer {
    /// 主图和actual Select之后捕获；所有来源费用由已获准同版计划支付。
    pub(in crate::canvas_wgpu) fn encode_temporal_capture(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        sky_history_ready: bool,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let Some(PendingFrame::Motion(candidate)) = self.temporal.pending.as_mut() else {
            return work;
        };
        assert_eq!(
            self.mesh.instances.len() as u64,
            u64::from(candidate.layout.sources)
        );
        let mut mask = 0u32;
        for view in &mut candidate.snapshot.views {
            // 此布尔由同帧实际环境执行后的原Cube owner/sky BG资格给出，不用作者mode猜Ready。
            view.sky_history = sky_history_ready && view.taa && view.cloud.is_none();
            view.lod = self.lod_active_views[view.slot as usize];
            if view.lod {
                mask |= 1 << view.slot;
            }
        }
        let mut reads = Vec::new();
        if candidate.snapshot.key.storage {
            let [models, _, references, metadata] = self
                .instance_buffers
                .storage_buffers()
                .expect("Storage capture对象表");
            let [model_lease, _, reference_lease, metadata_lease] = self
                .instance_buffers
                .storage_leases()
                .expect("Storage capture原票据");
            reads.extend([
                model_lease.clone(),
                reference_lease.clone(),
                metadata_lease.clone(),
            ]);
            let selected = if let Some(lod) = self.lod.as_ref().filter(|_| mask != 0) {
                let (buffer, lease, count) = lod.temporal_selected();
                assert_eq!(
                    candidate.lod_sources, count,
                    "actual LOD目录不能在Temporal commit后替换"
                );
                reads.push(lease.clone());
                buffer
            } else {
                // 该分支counts.z=0不读取selected；用独立input实际句柄，不能alias写candidate。
                &candidate.bindings.previous.buffer
            };
            assert_eq!(
                candidate.capture_params,
                [candidate.layout.sources, candidate.lod_sources, mask, 0],
                "capture实际LOD mask必须与冷参数同版"
            );
            self.temporal
                .capture_program
                .as_ref()
                .expect("pure准入后已有获准capture PSO")
                .encode(
                    device,
                    encoder,
                    candidate,
                    [models, references, metadata],
                    selected,
                );
            work.compute_dispatches = 1;
            work.pipeline_bind_calls = 1;
            work.resource_bind_calls = 1;
        } else if candidate.layout.sources > 0 {
            let source = self
                .instance_buffers
                .attribute_buffer()
                .expect("Attributes当前144B");
            reads.push(
                self.instance_buffers
                    .attribute_lease()
                    .expect("Attributes capture票据")
                    .clone(),
            );
            encoder.copy_buffer_to_buffer(
                source,
                0,
                &candidate.snapshot.rows.buffer,
                0,
                u64::from(candidate.layout.sources) * 144,
            );
            work.buffer_copy_commands = 1;
            work.buffer_copy_bytes = u64::from(candidate.layout.sources) * 144;
        }
        capture::retain_capture(candidate, encoder, reads);
        if candidate.color.is_some() {
            let auxiliary = self
                .targets
                .as_ref()
                .and_then(|targets| targets.auxiliary.as_ref())
                .expect("TAA同帧有效辅助解析目标");
            let (depth, _) = auxiliary.depth().expect("TAA已合并真实depth需求");
            let (id, _) = auxiliary.object_id().expect("TAA已合并真实ID需求");
            let reactive = self
                .targets
                .as_ref()
                .and_then(|targets| targets.reactive_texture())
                .expect("TAA同帧实际已解析Reactive覆盖");
            work += super::color::encode_color_capture(candidate, encoder, depth, id, reactive);
        }
        candidate.captured = true;
        work
    }
    /// NoRender返回None；motion-off实际Render返回轻量Gap并只在submitted失效历史。
    pub(in crate::canvas_wgpu) fn take_temporal_participant(
        &mut self,
        context: Arc<xor_gpu::GpuContext>,
        ordinal: u64,
        upload_ticket: crate::canvas_wgpu::uploads::UploadTicket,
    ) -> Option<Box<dyn xor_gpu::GpuFrameParticipant>> {
        self.temporal.pending.take().map(|frame| {
            Box::new(TemporalParticipant {
                upload_ticket,
                owner: self.temporal.submitted.clone(),
                context,
                claim: ordinal,
                frame: Some(frame),
                prepared: false,
                wind: self.wind.pending.take(),
                skin_ready: self.skin_current_snapshot(),
                particles_ready: self.particles.take_submission(),
            }) as Box<dyn xor_gpu::GpuFrameParticipant>
        })
    }
    /// 真正已提交baseline序号；不将encode、GPU完成回调或scene_revision混为同一权威。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn temporal_submitted_sequence(&self) -> Option<u64> {
        self.temporal
            .submitted
            .last
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.sequence)
    }
    /// 第二renderer在真实prepare阶段一次拒绝，核验整封套无Queue提交和历史发布。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn fail_next_temporal_prepare(&self) {
        self.temporal
            .submitted
            .fail_next_prepare
            .store(true, std::sync::atomic::Ordering::Release);
    }
}
