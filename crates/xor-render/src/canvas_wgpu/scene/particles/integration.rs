//! 原normal/recovery纯计划与同一commit消费；不从回调线程创建资源。
use super::*;
use crate::canvas_wgpu::{
    scene::{SceneRenderer, targets::FrameTargets},
    uploads::FrameUploads,
    views::FrameViewsPlan,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_scene_particles(
        &self,
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        scene: &crate::canvas_scene::CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        time: f64,
    ) -> Result<ParticleFramePlan, crate::canvas_wgpu::CanvasRenderError> {
        self.particles.plan(
            device,
            plan::ParticlePlanInputs {
                scene,
                views,
                time,
                fog: super::super::fog::FogUniform::from_input(
                    (self.config.debug_view == crate::production::DebugViewMode::Lit)
                        .then_some(scene.environment.fog.as_ref())
                        .flatten(),
                ),
            },
            uploads,
            (self.instance_buffers.resource_budget(), &self.target_budget),
        )
    }
    pub(in crate::canvas_wgpu) fn commit_scene_particles(
        &mut self,
        device: &wgpu::Device,
        plan: ParticleFramePlan,
        views: &FrameViewsPlan,
    ) {
        self.particles
            .commit(device, plan, self.targets.as_ref(), views);
    }
}
impl ParticleState {
    pub(super) fn commit(
        &mut self,
        device: &wgpu::Device,
        plan: ParticleFramePlan,
        targets: Option<&FrameTargets>,
        views: &FrameViewsPlan,
    ) {
        let ParticleFramePlan::Render { emitters, time } = plan else {
            self.pending = None;
            return;
        };
        self.current.clear();
        let mut ready = Vec::with_capacity(emitters.len());
        for p in emitters {
            let stride = p.stride;
            let (buffers, emitter, staging) = plan::create(device, p, views);
            let programs = self.programs.as_ref().expect("联合预算已获准四个PSO");
            let (simulation, compact) = bindings::compute(device, programs, &buffers);
            let depth = targets
                .and_then(|t| t.auxiliary.as_ref())
                .and_then(|a| a.depth())
                .expect("粒子内部需求已生产同帧Reverse深度")
                .1;
            let draw = bindings::draw(device, programs, &buffers, stride, depth, views);
            let encoded = Arc::new(std::sync::atomic::AtomicBool::new(false));
            ready.push(owner::ReadyEmitter {
                id: emitter.id.clone(),
                parameters: emitter.parameters,
                clock: Default::default(),
                buffers: buffers.clone(),
                staging: Some(staging),
                encoded: encoded.clone(),
            });
            self.current.push(owner::ParticleBatch {
                emitter,
                buffers,
                simulation,
                compact,
                draw,
                encoded,
            });
        }
        self.pending = Some(history::ParticleSubmission::new(
            self.submitted.clone(),
            ready,
            time,
            self.diagnostics.clone(),
        ));
    }
    pub(in crate::canvas_wgpu) fn take_submission(&mut self) -> Option<ParticleSubmission> {
        self.pending.take()
    }
}
