//! 单encoder实际写入seed与全部mip；成功编码不是完成proof，M1没有查询消费方。
mod depth;
mod pyramid;
mod selection;

use super::state::OcclusionProducer;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::canvas_wgpu::uploads::FrameUploads;

/// 仅在全部计划获准并提交Scene资源后借用实际Buffer；不缓存跨版本原始GPU句柄。
pub(in crate::canvas_wgpu::scene) struct SeedInputBuffers<'a> {
    pub(in crate::canvas_wgpu::scene) transforms: &'a wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) appearances: &'a wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) references: &'a wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) metadata: &'a wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) materials: &'a wgpu::Buffer,
    /// Selection真正读取的refs/meta/material三表；变换只用于容量合同，另由Depth读取。
    pub(in crate::canvas_wgpu::scene) read_leases: [&'a ResourceLease; 3],
}

/// 使用真实compute pass beginning/end查询；禁止把encoder时间戳当严格阶段边界。
pub(in crate::canvas_wgpu::scene) struct PyramidTimestamps<'a> {
    pub(in crate::canvas_wgpu::scene) query_set: &'a wgpu::QuerySet,
    pub(in crate::canvas_wgpu::scene) beginning: u32,
    pub(in crate::canvas_wgpu::scene) end: u32,
}

impl OcclusionProducer {
    pub(in crate::canvas_wgpu::scene) fn encode_selection(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        inputs: SeedInputBuffers<'_>,
        timestamps: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) -> u32 {
        if !self.active {
            return 0;
        }
        let Some(catalog) = &self.catalog else {
            return 0;
        };
        let c = self.capacities.expect("实际渲染已有容量计划");
        assert_eq!(
            [
                inputs.transforms.size(),
                inputs.appearances.size(),
                inputs.references.size(),
                inputs.metadata.size(),
                inputs.materials.size()
            ],
            [
                c.transforms,
                c.appearances,
                c.references,
                c.metadata,
                c.materials
            ],
            "实际提交容量必须等于失败前Scene计划"
        );
        for (buffer, lease) in [inputs.references, inputs.metadata, inputs.materials]
            .into_iter()
            .zip(inputs.read_leases)
        {
            assert_eq!(
                buffer.size(),
                lease.bytes(),
                "Selection输入须配同一实际容量凭证"
            );
            uploads.retain_frame_resource(lease.clone());
        }
        selection::encode(
            device,
            encoder,
            uploads,
            self.pipelines.as_ref().unwrap(),
            catalog,
            inputs,
            timestamps,
        );
        let dispatches = 2 + u32::from(catalog.plan.has_aliases);
        self.mark_recorded();
        dispatches
    }

    /// 所有view必须先encode_depth，再在同encoder按View顺序构建HZB；NoRender不调用本函数。
    pub(in crate::canvas_wgpu::scene) fn encode_pyramid(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        slot: u32,
        timestamps: Option<PyramidTimestamps<'_>>,
    ) -> u32 {
        if !self.active {
            return 0;
        }
        let index = self
            .frame_views
            .iter()
            .position(|v| v.slot == slot)
            .expect("实际slot来自已提交计划");
        let view = &self.views[index];
        pyramid::encode(
            encoder,
            uploads,
            self.pipelines.as_ref().unwrap(),
            view,
            timestamps,
        );
        let count = view.recipes.recipes.len() as u32;
        self.mark_recorded();
        count
    }
}
