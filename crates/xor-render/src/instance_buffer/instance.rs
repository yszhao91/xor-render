//! 原所有者的instance职责；复用同一模型和执行合同。

/// 实例数据结构
///
/// 包含每个实例的变换矩阵和颜色信息
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InstanceData {
    /// 4x4变换矩阵（行主序）
    pub transform: [[f32; 4]; 4],
    /// RGBA颜色
    pub color: [f32; 4],
}

impl InstanceData {
    /// 创建新的实例数据
    pub fn new(transform: [[f32; 4]; 4], color: [f32; 4]) -> Self {
        Self { transform, color }
    }

    /// 创建单位变换的实例
    pub fn identity() -> Self {
        Self {
            transform: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    /// 创建带位置的实例
    pub fn with_position(x: f32, y: f32, z: f32) -> Self {
        Self {
            transform: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [x, y, z, 1.0],
            ],
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    /// 设置颜色
    pub fn with_color(mut self, color: [f32; 4]) -> Self {
        self.color = color;
        self
    }

    /// 获取实例数据的字节大小
    pub fn size_in_bytes() -> usize {
        std::mem::size_of::<Self>()
    }
}

impl Default for InstanceData {
    fn default() -> Self {
        Self::identity()
    }
}

/// 实例缓冲句柄
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InstanceBufferHandle(pub(super) u64);

impl InstanceBufferHandle {
    /// 创建新句柄
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    /// 获取句柄ID
    pub fn id(&self) -> u64 {
        self.0
    }

    /// 创建无效句柄
    pub fn invalid() -> Self {
        Self(u64::MAX)
    }

    /// 检查句柄是否有效
    pub fn is_valid(&self) -> bool {
        self.0 != u64::MAX
    }
}

/// 实例缓冲信息
#[derive(Debug)]
pub(super) struct InstanceBufferInfo {
    /// 实例数据
    pub(super) instances: Vec<InstanceData>,
    /// 缓冲容量
    pub(super) capacity: usize,
    /// 是否需要更新
    pub(super) dirty: bool,
}

impl InstanceBufferInfo {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            instances: Vec::with_capacity(capacity),
            capacity,
            dirty: false,
        }
    }

    pub(super) fn add(&mut self, instance: InstanceData) -> Result<(), String> {
        if self.instances.len() >= self.capacity {
            return Err("实例缓冲已满".to_string());
        }
        self.instances.push(instance);
        self.dirty = true;
        Ok(())
    }

    pub(super) fn clear(&mut self) {
        self.instances.clear();
        self.dirty = true;
    }

    pub(super) fn count(&self) -> usize {
        self.instances.len()
    }

    pub(super) fn is_full(&self) -> bool {
        self.instances.len() >= self.capacity
    }

    pub(super) fn memory_usage(&self) -> usize {
        self.capacity * InstanceData::size_in_bytes()
    }
}
