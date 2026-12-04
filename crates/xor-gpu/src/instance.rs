//! 实例描述符与实际Instance闭合创建，不能把外部flags冒充设备来源。

/// 保留实际创建flags的GPU实例；仅通过new创建，不支持裸Instance拼装或Clone。
///
/// Surface可借用instance()创建，随后将本owner交给request_owned请求设备。
/// 不公开flags修改或拆件入口，避免DX12间接builtin补偿的来源证明被替换。
pub struct GpuInstance {
    instance: wgpu::Instance,
    flags: wgpu::InstanceFlags,
}

impl GpuInstance {
    /// 用同一描述符创建实际实例并保存真正传入的flags；不额外覆盖环境或默认值。
    /// 描述符非法时保持wgpu本身的验证与panic合同。
    pub fn new(descriptor: wgpu::InstanceDescriptor) -> Self {
        let flags = descriptor.flags;
        Self {
            instance: wgpu::Instance::new(descriptor),
            flags,
        }
    }

    /// 借用实际实例创建兼容Surface；调用者不能用裸实例另造已知flags的owner。
    pub fn instance(&self) -> &wgpu::Instance {
        &self.instance
    }

    /// 只供本crate消费闭合创建结果，不是公开来源拼装接口。
    pub(crate) fn into_request_parts(self) -> (wgpu::Instance, wgpu::InstanceFlags) {
        (self.instance, self.flags)
    }
}
