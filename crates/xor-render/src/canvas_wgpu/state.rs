//! 宿主帧附件与renderer状态；字段只对共享Canvas内部模块可见。
use super::*;

/// 外部宿主提供的当前帧附件。
pub struct WgpuCanvasTarget<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub color_view: &'a wgpu::TextureView,
    pub resolve_target: Option<&'a wgpu::TextureView>,
    pub format: wgpu::TextureFormat,
    pub width: u32,
    pub height: u32,
    pub sample_count: u32,
}

/// 共同帧的真实颜色附件；设备、队列与编码器只从工厂帧取得。
/// 场景与原UI仍共享同一个宿主encoder，附件须由该可信宿主同设备创建。
pub struct WgpuCanvasAttachments<'a> {
    pub color_view: &'a wgpu::TextureView,
    pub resolve_target: Option<&'a wgpu::TextureView>,
    pub format: wgpu::TextureFormat,
    pub width: u32,
    pub height: u32,
    pub sample_count: u32,
}

/// 在 xor-ui 拥有的 Surface 帧中渲染 Xor 三维场景。
///
/// 画布本身仍归 xor-ui 管理；本类型只编码场景颜色、深度和相机命令，
/// 随后由 xor-ui 在同一附件上叠加 Gizmo、文字和其他编辑器控件。
pub struct WgpuCanvasRenderer {
    /// 实际工厂产生的设备域；强owner防止地址重用，不以Device局部编号判断来源。
    pub(super) gpu_context: Option<std::sync::Arc<xor_gpu::GpuContext>>,
    /// 持久场景含程序目录与资源状态；堆持有避免原生宿主在构造/错误返回中叠加大栈副本。
    pub(super) scene: Box<SceneRenderer>,
    pub(super) camera: OrbitCamera,
    pub(super) interaction: SceneInteractionController,
    pub(super) view_interactions: super::view_interaction::ViewInteractions,
    pub(super) scene_snapshot: CanvasSceneSnapshot,
    /// 与当前局部场景原子发布的世界框架；旧输出独立保存编码时的框架。
    pub(super) world_frame: crate::canvas_world::CanvasWorldFrame,
    /// 仅标记发布入口语义；零原点世界源也须严格继承相机，不保存第二份作者数据。
    pub(super) world_source_active: bool,
    /// 跨文档所有权移交后，数值相同的作者相机也必须重新绑定。
    pub(super) camera_rebind_required: bool,
    pub(super) lightmap_source: super::facade::lightmap::LightmapSourceCache,
    /// 原Host注入的模拟时间；Renderer不自行推进时钟。
    pub(super) simulation_time_seconds: f64,
    /// 坐标域退休的 Cancel 保留旧框架，等待宿主一次性消费回滚。
    pub(super) pending_world_cancellations: Vec<super::CanvasWorldCancellation>,
    pub(super) scene_revision: u64,
    /// 阴影caster几何/材质来源修订；环境-only更新不改变它。
    pub(super) shadow_asset_revision: u64,
    /// Alpha遮罩与其它采样纹理内容的作者修订。
    pub(super) shadow_texture_revision: u64,
    pub(super) source_cursor: Option<(crate::canvas_scene::CanvasSceneCursor, u64)>,
    pub(super) object_indices: HashMap<String, usize>,
    pub(super) pending_instances: HashSet<usize>,
    pub(super) asset_snapshot: RenderAssetSnapshot,
    pub(super) gizmo_mode: CanvasGizmoMode,
    pub(super) interaction_mode: CanvasInteractionMode,
    pub(super) display_style: CanvasDisplayStyle,
    pub(super) interaction_highlights: bool,
    pub(super) scene_dirty: bool,
    pub(super) lighting_dirty: bool,
    /// 作者灯变化与包围盒/TRS灯参数刷新分开；同次成功计划只消费一次。
    pub(super) temporal_shading_dirty: bool,
    pub(super) assets_dirty: bool,
    pub(super) texture_residency_dirty: bool,
    pub(super) texture_residency_error: Option<String>,
    /// 只标选中的HDR源；不失效普通几何、材质或灯缓存。
    pub(super) environment_source_dirty: bool,
    pub(super) environment_params_dirty: bool,
    pub(super) format: wgpu::TextureFormat,
    pub(super) sample_count: u32,
    pub(super) upload_pool: uploads::FrameUploadPool,
    /// 编码成功的候选采样相位；与仅成功submit晋升的历史资格分开。
    pub(super) temporal_sample_ordinal: u64,
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_canvas_host_state_stays_within_default_stack_budget() {
        // 原生宿主嵌入Canvas并经过Result/Option返回；资源目录不能再次随宿主放到栈上。
        // 固定16KiB宿主预算为Windows默认1MiB栈保留初始化、错误检查和帧调度空间。
        assert!(std::mem::size_of::<super::WgpuCanvasRenderer>() <= 16 * 1024);
    }
}
