//! 只从真实Instance的Adapter请求设备；不提供裸Adapter/Device与身份的拼装入口。
use crate::{
    GpuContextError, GpuInstance, IndexedIndirectCountSupport, format, indirect, indirect_count,
};
use std::sync::Arc;

/// UI与场景渲染共用的实际设备来源。
///
/// 字段私有且不实现Clone/Default；调用者只能克隆工厂返回的Arc保持同一来源。
/// wgpu 29原生Device/Buffer的公开Eq只含实例内编号，不能用它验证跨Instance身份。
/// 本类型不允许from_parts或手工绑定任意设备；跨模块按Arc::ptr_eq核对同一工厂产物。
pub struct GpuContext {
    /// 保留实际请求来源；原生设备自身也持有后端Global，不依赖局部编号延长寿命。
    _instance: wgpu::Instance,
    /// 只有消费闭合GpuInstance才已知；兼容裸Instance请求保持None。
    instance_flags: Option<wgpu::InstanceFlags>,
    adapter: wgpu::Adapter,
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    /// 同次Adapter/Device请求后一次冷查询；不在每帧重新读取HAL能力。
    indirect_count_support: IndexedIndirectCountSupport,
    pub(crate) device_loss: Arc<crate::device_loss::DeviceLossState>,
    pub(crate) frame_state: crate::frame::ContextFrameState,
}

impl GpuContext {
    /// 从传入Instance请求Adapter，再按实际Adapter选择描述符并创建唯一Device/Queue。
    ///
    /// 兼容Surface须由该Instance创建；描述符特性/限额须来自此处提供的Adapter。
    /// 请求失败返回原wgpu错误；描述符非法时遵循wgpu自身的验证与panic合同。
    /// 描述符使用静态label，避免把临时Adapter查询结果或外部借用保存在Context中。
    /// 此兼容入口不能恢复实际Instance flags；MDI能力保持保守关闭。
    pub async fn request<F>(
        instance: wgpu::Instance,
        options: &wgpu::RequestAdapterOptions<'_, '_>,
        descriptor: F,
    ) -> Result<Arc<Self>, GpuContextError>
    where
        F: FnOnce(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>,
    {
        Self::request_inner(instance, None, options, descriptor).await
    }

    /// 消费闭合实例并保留实际flags；Surface须预先由其instance()创建。
    /// 新能力只使用这个owner的Adapter/Device请求结果，不接受独立裸设备或flags证明。
    pub async fn request_owned<F>(
        instance: GpuInstance,
        options: &wgpu::RequestAdapterOptions<'_, '_>,
        descriptor: F,
    ) -> Result<Arc<Self>, GpuContextError>
    where
        F: FnOnce(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>,
    {
        let (instance, flags) = instance.into_request_parts();
        Self::request_inner(instance, Some(flags), options, descriptor).await
    }

    async fn request_inner<F>(
        instance: wgpu::Instance,
        instance_flags: Option<wgpu::InstanceFlags>,
        options: &wgpu::RequestAdapterOptions<'_, '_>,
        descriptor: F,
    ) -> Result<Arc<Self>, GpuContextError>
    where
        F: FnOnce(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>,
    {
        let adapter = instance
            .request_adapter(options)
            .await
            .map_err(GpuContextError::RequestAdapter)?;
        let descriptor = descriptor(&adapter);
        let (device, queue) = adapter
            .request_device(&descriptor)
            .await
            .map_err(GpuContextError::RequestDevice)?;
        let device_loss = Arc::new(crate::device_loss::DeviceLossState::default());
        let callback_state = Arc::clone(&device_loss);
        device.set_device_lost_callback(move |reason, message| {
            callback_state.record(reason, message);
        });
        let indirect_count_support = indirect_count::query(&adapter, &device, instance_flags);
        Ok(Arc::new(Self {
            _instance: instance,
            instance_flags,
            adapter,
            device: Arc::new(device),
            queue: Arc::new(queue),
            indirect_count_support,
            device_loss,
            frame_state: crate::frame::ContextFrameState::default(),
        }))
    }

    /// 本Context实际请求的设备强owner；克隆Arc不会建立第二个身份域。
    pub fn device(&self) -> &Arc<wgpu::Device> {
        &self.device
    }

    /// 与owned Device在同一次request_device返回的队列。
    pub fn queue(&self) -> &Arc<wgpu::Queue> {
        &self.queue
    }

    /// 实际来源Adapter，只用于查询；不得把它另请求的裸设备冒充本Context。
    pub fn adapter(&self) -> &wgpu::Adapter {
        &self.adapter
    }

    /// 实际来源Adapter的降级能力，配合requested Device特性判断具体Shader合同。
    pub fn downlevel_capabilities(&self) -> wgpu::DownlevelCapabilities {
        self.adapter.get_downlevel_capabilities()
    }

    /// 返回闭合创建时真正传入的flags；兼容裸Instance无法查询来源，返回None。
    pub fn known_instance_flags(&self) -> Option<wgpu::InstanceFlags> {
        self.instance_flags
    }

    /// 返回本实际设备是否获准全局first_instance的固定count多重间接绘制。
    ///
    /// 要求Device已启用COUNT和FIRST_INSTANCE、实际INDIRECT_EXECUTION及已知实例来源。
    /// DX12另要求真实VALIDATION_INDIRECT_CALL，否则builtin补偿失效。
    /// 仅对应wgpu的特性承诺；core验证分块及Vulkan私有数量上限仍可能拆成多条HAL命令。
    pub fn supports_multi_draw_indexed_indirect(&self) -> bool {
        indirect::supported(
            self.adapter.get_info().backend,
            self.device.features(),
            self.downlevel_capabilities().flags,
            self.instance_flags,
        )
    }

    /// 同一owned设备的GPU计数绘制能力快照；不等同原fixed MDI gate。
    /// 未知来源/DX12/未获准上限保守关闭；容量与目录仍须渲染器联合准入。
    pub fn indexed_indirect_count_support(&self) -> IndexedIndirectCountSupport {
        self.indirect_count_support
    }

    /// 返回本owned Device获准的格式使用/采样能力，而非Adapter所有可选能力。
    /// 未请求格式本身的必要特性时返回全空；不创建Texture或验证探针。
    pub fn format_features(
        &self,
        texture_format: wgpu::TextureFormat,
    ) -> wgpu::TextureFormatFeatures {
        format::authorized(
            texture_format,
            self.device.features(),
            self.downlevel_capabilities().flags,
            self.adapter.get_texture_format_features(texture_format),
        )
    }
}
