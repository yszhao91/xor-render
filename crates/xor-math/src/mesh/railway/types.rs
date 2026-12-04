use super::super::IndexedTriangleMesh3;

/// 轨道截面与沿线铺设参数；所有长度以米（m）计，Xor 世界空间 Y 轴向上。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailwayTrackOptions {
    /// 相邻轨枕的世界距离（m）。
    pub sleeper_spacing: f32,
    /// 两根钢轨中心间距（m）。
    pub track_gauge: f32,
    /// 钢轨的横向宽度与高度（m）。
    pub rail_width: f32,
    pub rail_height: f32,
    /// 轨枕沿横向的长度、沿轨道方向的宽度和高度（m）。
    pub sleeper_length: f32,
    pub sleeper_width: f32,
    pub sleeper_height: f32,
    /// 分块长度（m）；每块可独立进入资产与 LOD 管线。
    pub chunk_length: f32,
}

impl Default for RailwayTrackOptions {
    fn default() -> Self {
        Self {
            sleeper_spacing: 0.6,
            track_gauge: 1.435,
            rail_width: 0.15,
            rail_height: 0.17,
            sleeper_length: 2.6,
            sleeper_width: 0.24,
            sleeper_height: 0.18,
            chunk_length: 32.0,
        }
    }
}

/// 一次生成调用的输入与输出上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailwayTrackLimits {
    /// 单次允许的路径点数。
    pub max_path_points: usize,
    /// 单次允许生成的轨枕数。
    pub max_sleepers: usize,
    /// 单次允许生成的分块数。
    pub max_chunks: usize,
    /// 每一块内的单个材质网格顶点上限。
    pub max_vertices_per_mesh: usize,
}

impl Default for RailwayTrackLimits {
    fn default() -> Self {
        Self {
            max_path_points: 128,
            max_sleepers: 2048,
            max_chunks: 64,
            max_vertices_per_mesh: 50_000,
        }
    }
}

/// 按累计世界距离（m）划分的可独立处理块，钢轨与轨枕保留独立材质网格。
#[derive(Debug, Clone, PartialEq)]
pub struct RailwayTrackChunk {
    /// 块在整条线路上的起始累计距离（m）。
    pub start_distance: f64,
    /// 块在整条线路上的结束累计距离（m）。
    pub end_distance: f64,
    /// 两条矩形梁代理钢轨合并的网格。
    pub rails: IndexedTriangleMesh3,
    /// 本块固定间距轨枕的网格。
    pub sleepers: IndexedTriangleMesh3,
}

/// 铁路网格和确定性铺设统计；累计长度以米（m）计。
#[derive(Debug, Clone, PartialEq)]
pub struct RailwayTrackMesh {
    /// 路径总长度（m）。
    pub total_length: f64,
    /// 实际生成的轨枕总数。
    pub sleeper_count: usize,
    /// 按累计路径长度排列的输出块。
    pub chunks: Vec<RailwayTrackChunk>,
}

/// 铁路输入、几何参数或输出预算无效。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailwayTrackError {
    /// 路径无效、含非有限坐标、重复点或无法构造截面标架。
    InvalidPath,
    /// 尺寸参数无效或轨距小于等于钢轨宽度。
    InvalidOptions,
    /// 路径点超过调用方上限。
    PathPointBudget { requested: usize, maximum: usize },
    /// 轨枕数超过调用方上限。
    SleeperBudget { requested: usize, maximum: usize },
    /// 分块数超过调用方上限。
    ChunkBudget { requested: usize, maximum: usize },
    /// 单块的一个材质网格顶点数超过调用方上限。
    MeshVertexBudget { requested: usize, maximum: usize },
}

impl core::fmt::Display for RailwayTrackError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidPath => f.write_str("铁路路径必须包含有限且不重复的点"),
            Self::InvalidOptions => f.write_str("铁路截面或分块参数必须是有限正数"),
            Self::PathPointBudget { requested, maximum } => {
                write!(f, "路径点数{requested}超过预算{maximum}")
            }
            Self::SleeperBudget { requested, maximum } => {
                write!(f, "轨枕数{requested}超过预算{maximum}")
            }
            Self::ChunkBudget { requested, maximum } => {
                write!(f, "分块数{requested}超过预算{maximum}")
            }
            Self::MeshVertexBudget { requested, maximum } => {
                write!(f, "单网格顶点数{requested}超过预算{maximum}")
            }
        }
    }
}

impl std::error::Error for RailwayTrackError {}
