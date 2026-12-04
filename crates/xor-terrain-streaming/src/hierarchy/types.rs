/// 世界米制包围球及误差；节点索引只属于所在不可变层次，不能跨版本缓存。
#[derive(Clone, Debug)]
pub struct TileNode {
    pub center: [f64; 3],
    pub radius: f64,
    pub geometric_error: f64,
    /// 内容标识由资源 Owner 解释，不在选择器中打开文件或执行网络请求。
    pub content: Option<String>,
    pub children: Vec<usize>,
}

/// 验证后的有根树，只支持替换式细化；不能用此合同解释叠加式内容。
#[derive(Debug)]
pub struct TileHierarchy {
    pub(super) nodes: Vec<TileNode>,
    pub(super) root: usize,
}

/// 正交高度为世界米；透视垂直视角为弧度。
#[derive(Clone, Copy, Debug)]
pub enum TileProjection {
    Perspective { vertical_fov_radians: f64 },
    Orthographic { vertical_size: f64 },
}

/// 必须传入所有需要共享该切面的视图；多个视图取最严格的误差。
#[derive(Clone, Copy, Debug)]
pub struct TileView {
    pub position: [f64; 3],
    pub height_pixels: u32,
    pub projection: TileProjection,
    pub maximum_error_pixels: f64,
}

/// CPU 遍历与请求预算；驻留字节预算仍归资源系统，不能以这里的节点数替代。
#[derive(Clone, Copy, Debug)]
pub struct TileSelectionBudget {
    pub maximum_visited: usize,
    pub maximum_requests: usize,
}

impl Default for TileSelectionBudget {
    fn default() -> Self {
        Self {
            maximum_visited: 8192,
            maximum_requests: 256,
        }
    }
}

/// selected 是不重叠的可绘切面；complete=false 时宿主不能将其发布为完整场景。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TileSelection {
    pub selected: Vec<usize>,
    /// 先祖先后后代，先保证冷启动覆盖；同次选择没有重复请求。
    pub requests: Vec<usize>,
    pub visited: usize,
    pub complete: bool,
    pub budget_limited: bool,
    /// 叶片数据本身仍不够精细的数量，不能将“可绘”误报为精度达标。
    pub unresolved_leaves: usize,
}

impl TileHierarchy {
    pub fn nodes(&self) -> &[TileNode] {
        &self.nodes
    }
    pub fn root(&self) -> usize {
        self.root
    }
}
