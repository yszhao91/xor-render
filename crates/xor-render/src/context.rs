//! 渲染设备抽象与轻量上下文装配。

use xor_base::XorResult;

/// 原生设备可跨线程共享；WebGPU 设备归浏览器线程所有。
#[doc(hidden)]
#[cfg(not(target_arch = "wasm32"))]
pub trait RenderDeviceThreadBound: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync + ?Sized> RenderDeviceThreadBound for T {}
#[doc(hidden)]
#[cfg(target_arch = "wasm32")]
pub trait RenderDeviceThreadBound {}
#[cfg(target_arch = "wasm32")]
impl<T: ?Sized> RenderDeviceThreadBound for T {}

/// 渲染设备抽象接口；浏览器设备不会被伪装成可跨线程访问的句柄。
pub trait RenderDevice: RenderDeviceThreadBound {
    fn initialize(&mut self) -> XorResult<()>;
    fn begin_frame(&mut self) -> XorResult<()>;
    fn end_frame(&mut self) -> XorResult<()>;
    fn name(&self) -> &str;
}

/// 与具体后端解耦的渲染上下文。
pub struct RenderContext {
    device: Option<Box<dyn RenderDevice>>,
}

impl RenderContext {
    pub fn new() -> Self {
        Self { device: None }
    }

    pub fn set_device(&mut self, device: Box<dyn RenderDevice>) {
        self.device = Some(device);
    }

    pub fn has_device(&self) -> bool {
        self.device.is_some()
    }
}

impl Default for RenderContext {
    fn default() -> Self {
        Self::new()
    }
}
