//! 本帧共享表面的借用消费合同；不会将可重用附件当跨帧快照。
use crate::canvas::{CanvasAuxiliaryOutputs, PhysicalCanvasRect};
use std::sync::Arc;

mod object_id;
mod object_picking;
pub use object_id::{CanvasObjectIdHit, CanvasObjectIdQuery, CanvasObjectIdQueryError};
pub use object_picking::{
    merge_object_pick_selection, CanvasObjectPickQueue, CanvasObjectPickResult,
    CanvasObjectPickRoute,
};
mod reconstruction;
pub use reconstruction::CanvasSurfacePositionError;

/// 解析深度仍为投影后的非线性值；线性化须使用本输出的逆VP。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasDepthConvention {
    /// wgpu裁剪域0..1，近0远1；源附件clear1、LessEqual。
    StandardZeroToOne,
    /// 当前相机域：wgpu裁剪0..1，近1远0；源附件clear0、GreaterEqual。
    /// 标准光空间阴影拥有独立约定，不能据此翻转Shadow深度。
    ReverseZeroToOne,
}

/// 多采样几何边界不混合对象属性；相同深度固定较小样本索引。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasSurfaceResolve {
    NearestDepthSample,
}

/// 运动向量的固定方向及坐标域，不把atlas区域移动当相机或物体运动。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasMotionVectorConvention {
    /// 当前减上一已提交帧的左上原点view UV；RGBA16F=`[du,dv,valid,coverage]`。
    CurrentMinusPreviousViewUv,
}

/// 单个有效视图的同版投影、源修订和输出语义。
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasSurfaceOutputMetadata {
    pub view_id: String,
    /// 纹理为宿主尺寸atlas；只允许消费当前view的有效区域。
    pub rect: PhysicalCanvasRect,
    pub target_extent: [u32; 2],
    /// 原始相机投影范围，仅供诊断；已裁剪逆VP的 NDC 必须按有效 rect 尺寸重建。
    pub projection_extent: [u32; 2],
    /// 编码序号，不表示GPU完成；取消帧不能当呈现事实。
    pub frame_index: u64,
    pub scene_revision: u64,
    /// 非零ID的CPU查找目录版本；不用于持久化场景身份。
    pub identity_generation: u64,
    pub requested: CanvasAuxiliaryOutputs,
    pub source_sample_count: u32,
    pub depth_convention: CanvasDepthConvention,
    pub resolve: CanvasSurfaceResolve,
    pub motion_convention: CanvasMotionVectorConvention,
    /// 列主序，已包含 raster 裁剪；使用有效 rect 范围和 wgpu NDC 重建局部位置。
    pub inverse_view_projection: [f32; 16],
    /// 逆 VP 返回局部位置；使用此编码时框架还原 f64 世界，不能读取 renderer 后来的原点。
    pub world_frame: crate::canvas_world::CanvasWorldFrame,
}

/// 本帧Opaque/Mask最近表面的输出。天空、Blend、工具叠加不属于这些附件。
/// 仅在consumer调用期间和同一encoder内消费；跨帧使用必须在此时复制。
/// 不得克隆Texture/View后当不可变历史输出使用。
pub struct WgpuCanvasSurfaceOutput<'a> {
    pub metadata: CanvasSurfaceOutputMetadata,
    pub(super) depth: Option<(&'a wgpu::Texture, &'a wgpu::TextureView)>,
    pub(super) normal_roughness: Option<(&'a wgpu::Texture, &'a wgpu::TextureView)>,
    pub(super) object_id: Option<(&'a wgpu::Texture, &'a wgpu::TextureView)>,
    pub(super) motion_vectors: Option<(&'a wgpu::Texture, &'a wgpu::TextureView)>,
    pub(super) linear_hdr: Option<(
        &'a wgpu::Texture,
        &'a crate::canvas_wgpu::resource_budget::ResourceLease,
    )>,
    pub(super) aov_leases: [Option<&'a crate::canvas_wgpu::resource_budget::ResourceLease>; 3],
    pub(super) identity_lease: Option<&'a crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub(super) source_objects: Option<&'a Arc<[String]>>,
}

impl WgpuCanvasSurfaceOutput<'_> {
    /// 实际Bloom/Tone来源（含已执行TAA），RGBA16F的RGB为1/64存储单位、A不缩放；不是物理线性FLOAT导出。
    pub fn linear_hdr_texture(&self) -> Option<&wgpu::Texture> {
        self.linear_hdr.map(|(t, _)| t)
    }
    /// 同帧token目录；index0为背景，仅在本次callback借用。
    pub fn object_id_sources(&self) -> Option<&[String]> {
        self.source_objects.map(|ids| ids.as_ref())
    }
    /// 仅本帧借用的R32Float纹理，可立即复制为独立AOV，不可保留为跨帧历史。
    pub fn depth_texture(&self) -> Option<&wgpu::Texture> {
        self.depth.map(|(texture, _)| texture)
    }
    /// 仅本帧借用的Rgba16Float纹理；坐标/覆盖范围见metadata。
    pub fn normal_roughness_texture(&self) -> Option<&wgpu::Texture> {
        self.normal_roughness.map(|(texture, _)| texture)
    }
    /// 仅本帧借用的R32Uint纹理；解释ID必须同时保存此帧CPU映射。
    pub fn object_id_texture(&self) -> Option<&wgpu::Texture> {
        self.object_id.map(|(texture, _)| texture)
    }
    /// 同帧Rgba16Float=`[du,dv,valid,coverage]`；valid不是颜色重投影/遮挡证明。
    pub fn motion_vectors_texture(&self) -> Option<&wgpu::Texture> {
        self.motion_vectors.map(|(texture, _)| texture)
    }
    /// 只借本帧解析纹理，跨帧历史必须在consumer内复制；方向见metadata。
    pub fn motion_vectors_view(&self) -> Option<&wgpu::TextureView> {
        self.motion_vectors.map(|(_, view)| view)
    }
    /// R32Float原始投影深度，当前Reverse背景0；旧输出依其同版约定解释。
    /// 没有请求时为None；远面也可深度0，覆盖须由同帧ID/法线判定。
    pub fn depth_view(&self) -> Option<&wgpu::TextureView> {
        self.depth.map(|(_, view)| view)
    }
    /// Rgba16Float：signed世界法线.xyz、实际粗糙度.w；背景全0。
    pub fn normal_roughness_view(&self) -> Option<&wgpu::TextureView> {
        self.normal_roughness.map(|(_, view)| view)
    }
    /// R32Uint，0背景；非零值只能借本次同版映射解释，不能当GPU槽或业务ID。
    pub fn object_id_view(&self) -> Option<&wgpu::TextureView> {
        self.object_id.map(|(_, view)| view)
    }
}

/// 公共渲染消费接口，在同一宿主encoder中编码后处理、查询或独立复制。
/// 必须无业务失败分支；自身请求/Buffer容量可在调用render之前完成预检。
pub trait WgpuCanvasOutputConsumer {
    /// 小截图只请求视图metadata，不会隐式创建任何辅助附件。
    fn needs_view_metadata(&self) -> bool {
        false
    }
    /// 同帧原生产图；捕获扩展借此保留真实producer/资源依赖。
    fn bind_frame_graph(
        &mut self,
        _graph: &crate::production::CompiledProductionGraph,
        _config: crate::production::ProductionRendererConfig,
    ) {
    }
    fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    );
}

impl<F> WgpuCanvasOutputConsumer for F
where
    F: FnMut(&wgpu::Device, &mut wgpu::CommandEncoder, &[WgpuCanvasSurfaceOutput<'_>]),
{
    fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    ) {
        self(device, encoder, outputs);
    }
}
