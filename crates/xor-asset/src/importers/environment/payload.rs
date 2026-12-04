//! 不可变线性RGBA32F载荷；没有任意外部hash或自动RGBA8转换入口。
use super::{validation, EnvironmentImportError, EnvironmentMetadata};
use std::sync::Arc;
/// 可信边界：所有safe构造必须先完整验证，发布后不提供可写像素/字段或未验证反序列化。
/// 下游可依赖此不变量免重复逐分量扫描；新增构造/Deserialize/可变入口必须重新验证。
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentPayload {
    width: u32,
    height: u32,
    rgba32f: Arc<[[f32; 4]]>,
    metadata: EnvironmentMetadata,
}
impl EnvironmentPayload {
    /// 程序化环境同样走严格维度/数值验证；导入元数据仅由受限HDR解析器产生。
    pub fn from_rgba32f(
        width: u32,
        height: u32,
        rgba32f: Arc<[[f32; 4]]>,
        metadata: EnvironmentMetadata,
    ) -> Result<Self, EnvironmentImportError> {
        let payload = Self {
            width,
            height,
            rgba32f,
            metadata,
        };
        payload.validate()?;
        Ok(payload)
    }
    pub fn validate(&self) -> Result<(), EnvironmentImportError> {
        validation::dimensions(self.width, self.height, 4096)?;
        let expected = validation::byte_count(self.width, self.height, 1)?;
        if self.rgba32f.len() != expected {
            return Err(EnvironmentImportError::InvalidHeader(
                "RGBA32F载荷长度与尺寸不一致",
            ));
        }
        self.metadata.validate()?;
        validation::samples(&self.rgba32f)
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn rgba32f(&self) -> &[[f32; 4]] {
        &self.rgba32f
    }
    pub fn rgba32f_arc(&self) -> Arc<[[f32; 4]]> {
        Arc::clone(&self.rgba32f)
    }
    pub fn metadata(&self) -> &EnvironmentMetadata {
        &self.metadata
    }
}
