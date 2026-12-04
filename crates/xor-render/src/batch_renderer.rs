/// 批处理渲染器模块
///
/// 实现渲染批处理优化，通过材质排序和合批减少 draw call 数量。
///
/// 核心功能：
/// - 按材质 ID 排序渲染对象
/// - 合并相同材质的 draw call
/// - 批次大小限制（最大 1000 个实例）
/// - 统计信息（批次数、合并率）
///
/// 最大批次大小（单个批次最多包含的实例数）
pub const MAX_BATCH_SIZE: usize = 1000;

/// 渲染对象
///
/// 表示一个需要渲染的对象，包含材质 ID 和变换矩阵。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderObject {
    /// 材质 ID
    pub material_id: u64,
    /// 变换矩阵（4x4）
    pub transform: [[f32; 4]; 4],
    /// 网格 ID（可选）
    pub mesh_id: Option<u64>,
}

impl RenderObject {
    /// 创建新的渲染对象
    pub fn new(material_id: u64, transform: [[f32; 4]; 4]) -> Self {
        Self {
            material_id,
            transform,
            mesh_id: None,
        }
    }

    /// 设置网格 ID
    pub fn with_mesh_id(mut self, mesh_id: u64) -> Self {
        self.mesh_id = Some(mesh_id);
        self
    }
}

/// 渲染批次
///
/// 表示一组使用相同材质的渲染对象。
#[derive(Debug, Clone)]
pub struct RenderBatch {
    /// 材质 ID
    pub material_id: u64,
    /// 批次中的渲染对象
    pub objects: Vec<RenderObject>,
}

impl RenderBatch {
    /// 创建新的渲染批次
    pub fn new(material_id: u64) -> Self {
        Self {
            material_id,
            objects: Vec::new(),
        }
    }

    /// 添加渲染对象到批次
    pub fn add_object(&mut self, object: RenderObject) {
        self.objects.push(object);
    }

    /// 获取批次中的对象数量
    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    /// 检查批次是否已满
    pub fn is_full(&self) -> bool {
        self.objects.len() >= MAX_BATCH_SIZE
    }
}

/// 批处理统计信息
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BatchStats {
    /// 总批次数
    pub batch_count: usize,
    /// 总对象数
    pub total_objects: usize,
    /// 原始 draw call 数（未合批前）
    pub original_draw_calls: usize,
    /// 合并后的 draw call 数
    pub merged_draw_calls: usize,
}

impl BatchStats {
    /// 计算合并率（0.0 到 1.0）
    ///
    /// 合并率 = (原始 draw call 数 - 合并后 draw call 数) / 原始 draw call 数
    pub fn merge_ratio(&self) -> f32 {
        if self.original_draw_calls == 0 {
            0.0
        } else {
            let saved = self
                .original_draw_calls
                .saturating_sub(self.merged_draw_calls);
            saved as f32 / self.original_draw_calls as f32
        }
    }

    /// 计算平均批次大小
    pub fn average_batch_size(&self) -> f32 {
        if self.batch_count == 0 {
            0.0
        } else {
            self.total_objects as f32 / self.batch_count as f32
        }
    }
}

/// 批处理渲染器
///
/// 负责收集渲染对象、按材质排序、合批并生成最终的渲染批次。
#[derive(Debug, Default)]
pub struct BatchRenderer {
    /// 待渲染的对象列表
    objects: Vec<RenderObject>,
    /// 生成的渲染批次
    batches: Vec<RenderBatch>,
    /// 统计信息
    stats: BatchStats,
}

impl BatchRenderer {
    /// 创建新的批处理渲染器
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加渲染对象
    pub fn add_object(&mut self, object: RenderObject) {
        self.objects.push(object);
    }

    /// 批量添加渲染对象
    pub fn add_objects(&mut self, objects: impl IntoIterator<Item = RenderObject>) {
        self.objects.extend(objects);
    }

    /// 清空所有对象和批次
    pub fn clear(&mut self) {
        self.objects.clear();
        self.batches.clear();
        self.stats = BatchStats::default();
    }

    /// 按材质 ID 排序渲染对象
    fn sort_by_material(&mut self) {
        self.objects.sort_by_key(|obj| obj.material_id);
    }

    /// 生成渲染批次
    ///
    /// 将排序后的对象按材质分组，并应用批次大小限制。
    pub fn build_batches(&mut self) {
        // 清空之前的批次
        self.batches.clear();

        // 如果没有对象，直接返回
        if self.objects.is_empty() {
            self.stats = BatchStats::default();
            return;
        }

        // 按材质排序
        self.sort_by_material();

        // 记录原始 draw call 数（每个对象一个 draw call）
        let original_draw_calls = self.objects.len();

        // 按材质分组并应用批次大小限制
        let mut current_batch: Option<RenderBatch> = None;

        for object in &self.objects {
            match &mut current_batch {
                Some(batch) if batch.material_id == object.material_id && !batch.is_full() => {
                    // 相同材质且批次未满，添加到当前批次
                    batch.add_object(object.clone());
                }
                _ => {
                    // 不同材质或批次已满，保存当前批次并创建新批次
                    if let Some(batch) = current_batch.take() {
                        self.batches.push(batch);
                    }
                    let mut new_batch = RenderBatch::new(object.material_id);
                    new_batch.add_object(object.clone());
                    current_batch = Some(new_batch);
                }
            }
        }

        // 保存最后一个批次
        if let Some(batch) = current_batch {
            self.batches.push(batch);
        }

        // 更新统计信息
        self.stats = BatchStats {
            batch_count: self.batches.len(),
            total_objects: self.objects.len(),
            original_draw_calls,
            merged_draw_calls: self.batches.len(),
        };
    }

    /// 获取生成的渲染批次
    pub fn batches(&self) -> &[RenderBatch] {
        &self.batches
    }

    /// 获取统计信息
    pub fn stats(&self) -> &BatchStats {
        &self.stats
    }

    /// 获取批次数量
    pub fn batch_count(&self) -> usize {
        self.batches.len()
    }

    /// 获取对象数量
    pub fn object_count(&self) -> usize {
        self.objects.len()
    }
}

#[cfg(test)]
mod tests;
