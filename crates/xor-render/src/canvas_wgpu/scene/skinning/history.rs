//! 同E68参与者持有不可变当前位置与私有previous输入；不建第二提交权威。
use super::owners::{OwnedBuffer, SkinResources};
use crate::canvas_wgpu::{scene::SceneRenderer, uploads::FrameUploads};
use std::sync::{atomic::Ordering, Arc};
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct SkinHistoryCandidate {
    pub(super) resources: Arc<SkinResources>,
    pub(super) previous: Arc<[Option<OwnedBuffer>]>,
}
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct SkinSnapshot {
    pub(super) resources: Arc<SkinResources>,
}
impl SkinHistoryCandidate {
    pub(in crate::canvas_wgpu::scene) fn snapshot(&self) -> SkinSnapshot {
        SkinSnapshot {
            resources: self.resources.clone(),
        }
    }
    pub(in crate::canvas_wgpu::scene) fn prepare(
        &self,
        previous: Option<&SkinSnapshot>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let Some(previous) = previous.filter(|p| {
            Arc::ptr_eq(&p.resources.sources, &self.resources.sources)
                && p.resources.ready.load(Ordering::Acquire)
        }) else {
            return;
        };
        for (slot, input) in self.previous.iter().enumerate() {
            let Some(input) = input else {
                continue;
            };
            if let Some(page) = previous
                .resources
                .pages
                .get(slot)
                .and_then(Option::as_ref)
                .filter(|p| p.positions.lease.bytes() == input.lease.bytes())
            {
                encoder.copy_buffer_to_buffer(
                    &page.positions.buffer,
                    0,
                    &input.buffer,
                    0,
                    input.lease.bytes(),
                );
            }
        }
        let owners = (self.clone(), previous.clone());
        xor_gpu::on_encoder_work_done(encoder, move || drop(owners));
    }
}
impl SkinSnapshot {
    pub(in crate::canvas_wgpu::scene) fn encoded(&self) -> bool {
        self.resources.encoded.load(Ordering::Acquire)
    }
    pub(in crate::canvas_wgpu::scene) fn submitted(&self) {
        self.resources.ready.store(true, Ordering::Release);
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn skin_motion_candidate(
        &self,
    ) -> Option<SkinHistoryCandidate> {
        self.skinning.history.clone()
    }
    pub(in crate::canvas_wgpu::scene) fn skin_current_snapshot(&self) -> Option<SkinSnapshot> {
        self.skinning.resources.as_ref().map(|r| SkinSnapshot {
            resources: r.clone(),
        })
    }
    pub(in crate::canvas_wgpu::scene) fn bind_skin_previous(
        &self,
        page: usize,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
    ) {
        let previous = self
            .skinning
            .history
            .as_ref()
            .and_then(|h| h.previous.get(page))
            .and_then(Option::as_ref)
            .expect("动态Motion私有previous实际页");
        uploads.retain_frame_resource(previous.lease.clone());
        pass.set_vertex_buffer(
            if self.pipelines.storage_instances {
                1
            } else {
                2
            },
            previous.buffer.slice(..),
        );
    }
}
