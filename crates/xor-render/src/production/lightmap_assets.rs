//! 外部静态GI的同源32F/half准备；不进入RGBA8/BC7或环境Cube派生。
mod source;
pub use source::RenderLightmapAsset;

/// 明确失败不发布部分owner；旧已编码读者的寿命由原账本/BG票据保持。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightmapAssetError(pub String);
impl std::fmt::Display for LightmapAssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for LightmapAssetError {}
