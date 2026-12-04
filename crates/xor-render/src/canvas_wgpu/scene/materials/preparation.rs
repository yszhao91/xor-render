//! 材质冷初始化计数；Mapped Uniform不冒充上传日志中的Copy字节。

/// 参数与采样分别报告实际创建时写入的字节。
pub(in crate::canvas_wgpu) struct MaterialBatchPreparation {
    pub parameter_upload_bytes: u64,
    pub sampling_upload_bytes: u64,
    pub bindings_created: u32,
}
