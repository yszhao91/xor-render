//! 外部非方向E/π的实际接收域；Ready表示本编码帧获准消费，不宣称baker或GPU完成。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LightmapFrameDiagnostics {
    pub requested: u32,
    pub ready: u32,
    pub stale: u32,
    pub unsupported: u32,
    pub missing: u32,
    /// 空视图留旧图票据，尚未发布本次receiver/Texture候选。
    pub pending: u32,
}
