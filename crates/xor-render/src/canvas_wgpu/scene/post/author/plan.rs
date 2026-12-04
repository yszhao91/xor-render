//! 原主target计划与本候选同时持原budget票据；拒绝/取消不发布任何Post状态。
use super::{uniform, AuthorPostState, PreparedScenePost};
use crate::canvas_wgpu::{
    scene::{targets::*, SceneRenderer},
    views::FrameViewsPlan,
    CanvasRenderError,
};
use std::sync::Arc;
pub(in crate::canvas_wgpu) enum AuthorPostPlan {
    NoRender,
    Disabled,
    Render {
        program: PreparedScenePost,
        output: AdmittedTargetAllocations,
        uniform: UniformPlan,
    },
}
pub(in crate::canvas_wgpu) enum UniformPlan {
    Unused,
    Reuse(Arc<uniform::ViewUniform>),
    New {
        stride: u64,
        lease: crate::canvas_wgpu::resource_budget::ResourceLease,
        // 仅新建/视口变化的冷候选持有大数组，常态Reuse不背负整份栈载荷。
        rows: Box<uniform::ViewRows>,
    },
}
impl AuthorPostPlan {
    pub(in crate::canvas_wgpu) fn enabled(&self) -> bool {
        matches!(self, Self::Render { .. })
    }
    pub(super) fn uniform_lease(
        &self,
    ) -> Option<&crate::canvas_wgpu::resource_budget::ResourceLease> {
        match self {
            Self::Render {
                uniform: UniformPlan::Reuse(u),
                ..
            } => Some(&u.lease),
            Self::Render {
                uniform: UniformPlan::New { lease, .. },
                ..
            } => Some(lease),
            _ => None,
        }
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) async fn plan_author_post(
        &mut self,
        context: Option<Arc<xor_gpu::GpuContext>>,
        source: Option<&Arc<xor_asset::PostProcessMaterialProgram>>,
        views: &FrameViewsPlan,
        extent: [u32; 2],
    ) -> Result<AuthorPostPlan, CanvasRenderError> {
        if !views.has_renderable_views() {
            return Ok(AuthorPostPlan::NoRender);
        }
        let Some(source) = source.filter(|_| views.has_scene_post_views()) else {
            return Ok(AuthorPostPlan::Disabled);
        };
        let context = context.ok_or(CanvasRenderError::GpuContextRequired)?;
        let program = if let Some(p) = self
            .author_post
            .program
            .as_ref()
            .filter(|p| p.digest == source.digest())
        {
            p.clone()
        } else {
            let p = crate::canvas_wgpu::compute::prepare_scene_post_program(
                self,
                context.clone(),
                source,
                extent,
            )
            .await
            .map_err(|e| match e {
                // 原Host额度/设备错误保持类型，不能包成Shader编译失败。
                crate::canvas_wgpu::compute::ComputeError::Renderer(error) => error,
                other => CanvasRenderError::ProgramPreparationFailed {
                    stage: "ScenePost Graphics",
                    reason: other.to_string(),
                },
            })?;
            PreparedScenePost {
                digest: source.digest(),
                program: p,
            }
        };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        if !context
            .format_features(wgpu::TextureFormat::Rgba16Float)
            .allowed_usages
            .contains(usage)
        {
            return Err(CanvasRenderError::ProgramPreparationFailed {
                stage: "ScenePost附件",
                reason: "真实格式缺HDR Copy/渲染/采样资格".into(),
            });
        }
        let output = AdmittedTargetAllocations::plan_requests(
            &mut self.target_pool,
            &self.target_budget,
            vec![AttachmentRequest {
                role: AttachmentRole::ScenePostHdr,
                key: AttachmentKey::d2(extent, wgpu::TextureFormat::Rgba16Float, 1, usage),
                label: "Xor immutable author ScenePost candidate",
                immutable_zero: false,
            }],
        )?;
        let rows = uniform::rows(views, extent);
        let uniform = if !program
            .program
            .owner
            .bindings
            .iter()
            .any(|b| b.binding == 2)
        {
            UniformPlan::Unused
        } else if let Some(u) = self.author_post.uniform.as_ref().filter(|u| u.rows == rows) {
            UniformPlan::Reuse(u.clone())
        } else {
            let (stride, bytes) = uniform::capacity(&context.device().limits())?;
            let mut reservation = self.target_budget.reserve(bytes).map_err(|_| {
                CanvasRenderError::GpuResourceBudgetExceeded {
                    resource: "ScenePost逐view Uniform",
                    requested_bytes: bytes,
                    reserved_bytes: self.target_budget.used_bytes(),
                    max_bytes: self.target_budget.limit_bytes(),
                }
            })?;
            UniformPlan::New {
                stride,
                rows: Box::new(rows),
                lease: reservation
                    .lease(bytes)
                    .expect("完整ScenePost Uniform已准入"),
            }
        };
        Ok(AuthorPostPlan::Render {
            program,
            output,
            uniform,
        })
    }
    pub(in crate::canvas_wgpu) fn commit_author_post(
        &mut self,
        device: &wgpu::Device,
        plan: AuthorPostPlan,
    ) {
        match plan {
            AuthorPostPlan::NoRender => (),
            AuthorPostPlan::Disabled => self.author_post = AuthorPostState::default(),
            AuthorPostPlan::Render {
                program,
                output,
                uniform,
            } => {
                let output = output
                    .create(device, &mut self.target_pool)
                    .pop()
                    .expect("已获准唯一ScenePost输出")
                    .1;
                let uniform = match uniform {
                    UniformPlan::Unused => None,
                    UniformPlan::Reuse(u) => Some(u),
                    UniformPlan::New {
                        stride,
                        lease,
                        rows,
                    } => Some(uniform::ViewUniform::create(device, stride, lease, *rows)),
                };
                let bindings = self.author_post.bindings.take();
                self.author_post = AuthorPostState {
                    program: Some(program),
                    output: Some(output),
                    uniform,
                    bindings,
                };
            }
        }
    }
}
