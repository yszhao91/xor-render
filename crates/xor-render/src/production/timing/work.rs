//! 实际API工作量；动态count最大容量与GPU活动数严格分开。
use serde::{Deserialize, Serialize};

/// 实际编码的 API 工作量；不表示硬件执行的顶点、片元或状态切换数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderWorkStats {
    pub draw_calls: u32,
    pub indexed_draw_calls: u32,
    /// 实际非索引draw_indirect调用；GPU存活数不计入CPU submitted_instances。
    #[serde(default)]
    pub indirect_draw_calls: u32,
    /// 由 GPU 生成实例数的实际间接调用；submitted_* 仅累计 CPU 已知的直接绘制。
    #[serde(default)]
    pub indirect_indexed_draw_calls: u32,
    /// multi_draw_indexed_indirect实际API调用数，已含在indirect_indexed_draw_calls中。
    /// 不代表一次调用必定对应一个HAL命令或所有候选都可见。
    #[serde(default)]
    pub multi_draw_indexed_indirect_calls: u32,
    /// 多绘制API消费的20B间接参数条目数；不是GPU可见实例或实际三角形数。
    #[serde(default)]
    pub multi_draw_argument_commands: u64,
    /// 公开动态count多绘制的真实API编码次数，仍计入indirect总调用。
    #[serde(default)]
    pub multi_draw_indexed_indirect_count_calls: u32,
    /// CPU已知的count命令最大容量；不是GPU实际活动命令数。
    #[serde(default)]
    pub multi_draw_count_max_argument_commands: u64,
    #[serde(default)]
    pub compute_dispatches: u32,
    /// 实际编码的Buffer复制次数；独立Temporal捕获不冒充普通上传重放。
    #[serde(default)]
    pub buffer_copy_commands: u32,
    /// 上述复制的实际字节量；不表示GPU带宽或完成时间。
    #[serde(default)]
    pub buffer_copy_bytes: u64,
    /// 真正编码的纹理复制次数；不可变历史捕获独立于普通上传重放。
    #[serde(default)]
    pub texture_copy_commands: u32,
    /// 对应实际纹理descriptor的逻辑复制字节量，不推导GPU时间或物理带宽。
    #[serde(default)]
    pub texture_copy_bytes: u64,
    /// 剔除候选绘制引用数量，不是假定的 GPU 可见对象数。
    #[serde(default)]
    pub visibility_candidates: u64,
    pub submitted_triangles: u64,
    pub submitted_lines: u64,
    /// 跨子网格、视图和 Pass 累计的 draw 实例数，不是唯一对象数。
    pub submitted_instances: u64,
    pub pipeline_bind_calls: u32,
    /// set_bind_group 调用数，不包括顶点/索引绑定；不声称驱动实际切换数。
    pub resource_bind_calls: u32,
    /// 实际几何页绑定次数；每次包含一对set_vertex_buffer/set_index_buffer调用。
    #[serde(default)]
    pub geometry_page_bind_calls: u32,
}

#[cfg(feature = "wgpu-backend")]
impl RenderWorkStats {
    /// 记录一次实际全屏三角绘制。
    pub(crate) fn fullscreen(&mut self) {
        self.draw_calls += 1;
        self.submitted_triangles += 1;
        self.submitted_instances += 1;
    }

    /// 记录一次实际索引绘制；线和三角形分别计数。
    pub(crate) fn indexed(&mut self, indices: u32, instances: u32, lines: bool) {
        self.draw_calls += 1;
        self.indexed_draw_calls += 1;
        self.submitted_instances += u64::from(instances);
        if lines {
            self.submitted_lines += u64::from(indices / 2) * u64::from(instances);
        } else {
            self.submitted_triangles += u64::from(indices / 3) * u64::from(instances);
        }
    }

    /// 参数由GPU生成，不伪造submitted_*；singleton保留普通间接API。
    pub(crate) fn indirect_indexed(&mut self, commands: u32) {
        self.draw_calls += 1;
        self.indexed_draw_calls += 1;
        self.indirect_indexed_draw_calls += 1;
        self.resource_bind_calls += 1;
        if commands > 1 {
            self.multi_draw_indexed_indirect_calls += 1;
            self.multi_draw_argument_commands += u64::from(commands);
        }
    }

    /// 仅记录一次真实count API；G3绑定由消费者按实际每run一次另记。
    pub(crate) fn indirect_indexed_count(&mut self, maximum: u32) {
        self.draw_calls += 1;
        self.indexed_draw_calls += 1;
        self.indirect_indexed_draw_calls += 1;
        self.multi_draw_indexed_indirect_count_calls += 1;
        self.multi_draw_count_max_argument_commands += u64::from(maximum);
    }
}

impl std::ops::AddAssign for RenderWorkStats {
    fn add_assign(&mut self, rhs: Self) {
        self.draw_calls += rhs.draw_calls;
        self.indexed_draw_calls += rhs.indexed_draw_calls;
        self.indirect_draw_calls += rhs.indirect_draw_calls;
        self.indirect_indexed_draw_calls += rhs.indirect_indexed_draw_calls;
        self.multi_draw_indexed_indirect_calls += rhs.multi_draw_indexed_indirect_calls;
        self.multi_draw_argument_commands += rhs.multi_draw_argument_commands;
        self.multi_draw_indexed_indirect_count_calls += rhs.multi_draw_indexed_indirect_count_calls;
        self.multi_draw_count_max_argument_commands += rhs.multi_draw_count_max_argument_commands;
        self.compute_dispatches += rhs.compute_dispatches;
        self.buffer_copy_commands += rhs.buffer_copy_commands;
        self.buffer_copy_bytes += rhs.buffer_copy_bytes;
        self.texture_copy_commands += rhs.texture_copy_commands;
        self.texture_copy_bytes += rhs.texture_copy_bytes;
        self.visibility_candidates += rhs.visibility_candidates;
        self.submitted_triangles += rhs.submitted_triangles;
        self.submitted_lines += rhs.submitted_lines;
        self.submitted_instances += rhs.submitted_instances;
        self.pipeline_bind_calls += rhs.pipeline_bind_calls;
        self.resource_bind_calls += rhs.resource_bind_calls;
        self.geometry_page_bind_calls += rhs.geometry_page_bind_calls;
    }
}
