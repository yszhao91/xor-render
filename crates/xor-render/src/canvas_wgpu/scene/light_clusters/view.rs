//! 每个视口缓存目录；参数在所属编码器完整写入，保持顺序提交与取消语义。
#[cfg(test)]
use super::{ClusterError, DepthParams};
use super::{ClusterPlan, LightClusters, ValidatedClusterParams};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

pub(in crate::canvas_wgpu::scene) struct ClusterView {
    pub(in crate::canvas_wgpu::scene) mask: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) plan: ClusterPlan,
    pub(super) compute_binding: wgpu::BindGroup,
    params: wgpu::Buffer,
    lights: wgpu::Buffer,
    leases: Option<ViewLeases>,
    pub(in crate::canvas_wgpu::scene) directory: Option<super::DirectoryResources>,
}

// 独立Compute测试允许未计费资源；生产创建入口始终传入三项完整凭证。
struct ViewLeases {
    mask: ResourceLease,
    params: ResourceLease,
    lights: ResourceLease,
}

impl ClusterView {
    /// 生产Scene绑定同时持实际mask凭证，缓存克隆不得遗忘旧分配。
    pub(in crate::canvas_wgpu::scene) fn mask_lease(&self) -> &ResourceLease {
        &self
            .leases
            .as_ref()
            .expect("生产目录必须已获准mask票据")
            .mask
    }

    /// 仅生产回归观察真实资源；raw句柄与票据成对，不能制造未计费测试owner。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_resources(
        &self,
    ) -> [(wgpu::Buffer, ResourceLease); 3] {
        let leases = self.leases.as_ref().expect("生产视图必须持完整容量凭证");
        [
            (self.mask.clone(), leases.mask.clone()),
            (self.params.clone(), leases.params.clone()),
            (self.lights.clone(), leases.lights.clone()),
        ]
    }

    /// 未来graph与实际复用必须克隆同一组allocation票据，不猜新id。
    pub(in crate::canvas_wgpu::scene) fn planned_leases(
        &self,
    ) -> ([ResourceLease; 3], Option<[ResourceLease; 2]>) {
        let l = self.leases.as_ref().expect("生产目录完整票据");
        (
            [l.mask.clone(), l.params.clone(), l.lights.clone()],
            self.directory.as_ref().map(|d| d.leases.clone()),
        )
    }

    /// 缩小视图后可能仍保留较大目录，诊断与当前版本预算须使用实际容量。
    pub(in crate::canvas_wgpu::scene) fn resident_bytes(&self) -> u64 {
        self.mask.size()
            + super::plan::PARAM_BYTES
            + self.directory.as_ref().map_or(0, |d| d.resident_bytes())
    }

    /// 同队列编码顺序提交时复用资源；容量增加或灯表换代才重新绑定。
    pub(in crate::canvas_wgpu::scene) fn reuse(
        &mut self,
        plan: ClusterPlan,
        lights: &wgpu::Buffer,
    ) -> bool {
        if !self.can_reuse(plan, lights) {
            return false;
        }
        self.plan = plan;
        true
    }

    /// 计划只观察复用条件；不能提前改变有效目录或分配GPU资源。
    pub(in crate::canvas_wgpu::scene) fn can_reuse(
        &self,
        plan: ClusterPlan,
        lights: &wgpu::Buffer,
    ) -> bool {
        plan.mask_bytes <= self.mask.size()
            && *lights == self.lights
            && plan.directory == self.plan.directory
    }

    pub(in crate::canvas_wgpu::scene) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        if let Some(directory) = &self.directory {
            directory.retain_resources(uploads);
        }
        if let Some(leases) = &self.leases {
            // Compute写mask及Shader读取并非可重放Copy；只跟随本帧真实命令寿命。
            uploads.retain_frame_resource(leases.mask.clone());
            uploads.retain_frame_resource(leases.params.clone());
            uploads.retain_frame_resource(leases.lights.clone());
        }
    }
}

impl LightClusters {
    /// 必须先对所有视图及全部存活版本求和预检，再调用创建；失败不改已有资源。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn create_view(
        &self,
        device: &wgpu::Device,
        plan: ClusterPlan,
        lights: &wgpu::Buffer,
    ) -> Result<ClusterView, ClusterError> {
        super::params::validate_bindings(&device.limits(), plan, lights.size())?;
        Ok(self.create_view_inner(device, plan, lights, None))
    }

    /// 生产入口必须带已准入的实际容量凭证，灯表别名复用原分配身份。
    pub(in crate::canvas_wgpu::scene) fn create_budgeted_view(
        &self,
        device: &wgpu::Device,
        params: &ValidatedClusterParams,
        lights: &wgpu::Buffer,
        leases: [ResourceLease; 3],
    ) -> ClusterView {
        let plan = params.plan;
        assert_eq!(params.light_capacity, lights.size());
        let [mask, params, light_lease] = leases;
        assert_eq!(mask.bytes(), plan.mask_bytes);
        assert_eq!(params.bytes(), super::plan::PARAM_BYTES);
        assert_eq!(light_lease.bytes(), lights.size());
        self.create_view_inner(
            device,
            plan,
            lights,
            Some(ViewLeases {
                mask,
                params,
                lights: light_lease,
            }),
        )
    }

    fn create_view_inner(
        &self,
        device: &wgpu::Device,
        plan: ClusterPlan,
        lights: &wgpu::Buffer,
        leases: Option<ViewLeases>,
    ) -> ClusterView {
        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor encoded local light per-view parameters"),
            size: super::plan::PARAM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mask = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor local light tile candidate source-order bitset"),
            size: plan.mask_bytes,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let compute_binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor cached local light compute view binding"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: lights.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: mask.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params_buffer.as_entire_binding(),
                },
            ],
        });
        ClusterView {
            mask,
            plan,
            compute_binding,
            params: params_buffer,
            lights: lights.clone(),
            leases,
            directory: None,
        }
    }

    /// 每帧完整参数进入本帧暂存；无需依赖被取消帧中的参数补丁。
    /// 兼容XY入口也写完整160B，便于同版配对；调用方须预留160B及对齐余量。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn write_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        view: &ClusterView,
        view_projection: [[f32; 4]; 4],
    ) -> Result<(), ClusterError> {
        self.write_depth_params(encoder, uploads, view, view_projection, None)
    }

    /// 校验深度模式与目录偏移后编码完整参数copy；拒绝路径不产生上传或依赖取消帧。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn write_depth_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        view: &ClusterView,
        view_projection: [[f32; 4]; 4],
        depth: Option<DepthParams>,
    ) -> Result<(), ClusterError> {
        let params = ValidatedClusterParams::from_fields(
            view.plan,
            view.lights.size(),
            view_projection,
            depth,
        )?;
        self.write_validated_params(encoder, uploads, view, &params);
        Ok(())
    }

    /// 生产参数已在纯计划中完整验证；写入阶段不再拒绝输入或新增容量预留。
    pub(in crate::canvas_wgpu::scene) fn write_validated_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        view: &ClusterView,
        params: &ValidatedClusterParams,
    ) {
        assert_eq!(view.plan, params.plan, "参数对应同一完整目录计划");
        assert_eq!(view.lights.size(), params.light_capacity);
        // 参数是实际日志Copy目标；同帧若已有Read票据，上传接口会升级并去重。
        if let Some(leases) = &view.leases {
            uploads.retain_resource(leases.params.clone());
        }
        uploads.write(encoder, &view.params, 0, params.bytes());
    }
}
