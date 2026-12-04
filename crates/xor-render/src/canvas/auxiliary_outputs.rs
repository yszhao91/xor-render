//! 逐画布的共享屏幕附件需求；默认关闭，不隐式分配附件或执行生产阶段。

/// 请求当前视图中不透明／AlphaMask最近表面的辅助输出。
/// 透明混合、工具线与高亮仍遵循原有独立绘制语义，不写入这些附件。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CanvasAuxiliaryOutputs {
    /// 当前Reverse-Z投影深度：1近、0远，背景为0；远面覆盖须联合ID/法线判断。
    pub depth: bool,
    /// 世界空间单位法线xyz，以及实际材质粗糙度w。
    pub normal_roughness: bool,
    /// 非零场景对象token；0表示背景，身份目录与本次输出同版。
    pub object_id: bool,
    /// 当前view UV减上一已提交view UV；RGBA16F还携带有效性和表面覆盖。
    pub motion_vectors: bool,
}

impl CanvasAuxiliaryOutputs {
    /// 无辅助输出请求；此值不产生辅助资源或Pass。
    pub const NONE: Self = Self {
        depth: false,
        normal_roughness: false,
        object_id: false,
        motion_vectors: false,
    };

    /// 当前请求是否完全关闭。
    pub const fn is_empty(self) -> bool {
        self.bits() == 0
    }

    /// 合并同一宿主中各有效视图的真实资源需求。
    pub const fn union(self, other: Self) -> Self {
        Self {
            depth: self.depth || other.depth,
            normal_roughness: self.normal_roughness || other.normal_roughness,
            object_id: self.object_id || other.object_id,
            motion_vectors: self.motion_vectors || other.motion_vectors,
        }
    }

    /// 是否包含另一份完整请求；不改变逐视图输出资格。
    pub const fn contains(self, other: Self) -> bool {
        self.bits() & other.bits() == other.bits()
    }

    /// 稳定的冷缓存键：Depth／NormalRoughness／ObjectID／Motion依次占bit0..3。
    pub const fn bits(self) -> u8 {
        self.depth as u8
            | ((self.normal_roughness as u8) << 1)
            | ((self.object_id as u8) << 2)
            | ((self.motion_vectors as u8) << 3)
    }
}
