use serde::{Deserialize, Serialize};

/// 资源 ID。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ResourceId(pub u64);

impl ResourceId {
    /// 创建新的资源 ID。
    pub fn new(id: u64) -> Self {
        Self(id)
    }
}

/// 渲染 Pass ID。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PassId(pub u64);

impl PassId {
    /// 创建新的 Pass ID。
    pub fn new(id: u64) -> Self {
        Self(id)
    }
}

/// 资源类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceType {
    /// 纹理资源。
    Texture,
    /// 缓冲区资源。
    Buffer,
    /// 渲染目标。
    RenderTarget,
    /// 深度模板缓冲。
    DepthStencil,
}

/// 资源访问模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccessMode {
    /// 只读。
    Read,
    /// 只写。
    Write,
    /// 读写。
    ReadWrite,
}

/// 资源描述。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceDesc {
    /// 资源 ID。
    pub id: ResourceId,
    /// 资源名称。
    pub name: String,
    /// 资源类型。
    pub resource_type: ResourceType,
    /// 宽度（纹理）。
    pub width: Option<u32>,
    /// 高度（纹理）。
    pub height: Option<u32>,
    /// 大小（缓冲区）。
    pub size: Option<u64>,
    /// 是否为临时资源。
    pub transient: bool,
}

/// 渲染 Pass 描述。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassDesc {
    /// Pass ID。
    pub id: PassId,
    /// Pass 名称。
    pub name: String,
    /// 输入资源。
    pub inputs: Vec<(ResourceId, AccessMode)>,
    /// 输出资源。
    pub outputs: Vec<(ResourceId, AccessMode)>,
}
