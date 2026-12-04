//! 对 RCMG 三维 BVH 的可复用数学门面。
use crate::Vec3;
use rcmg_geometry::AABB;
use rcmg_spatial::BvhIndex;
mod ray;

pub use rcmg_spatial::{BVHNode, BvhBuildOptions, BvhBuildStrategy};

/// 空间索引构造与更新预算。
#[derive(Debug, Clone, Copy)]
pub struct SpatialIndexLimits {
    /// 单棵索引允许的最大包围盒数。
    pub max_bounds: usize,
}

impl Default for SpatialIndexLimits {
    fn default() -> Self {
        Self { max_bounds: 65_536 }
    }
}

/// 已验证的三维 f32 轴对齐包围盒；坐标单位由调用场景定义。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds3 {
    min: Vec3,
    max: Vec3,
}

impl Bounds3 {
    /// 验证最小/最大角点并构造包围盒。
    pub fn new(min: Vec3, max: Vec3) -> Result<Self, BoundsError> {
        if !finite(min) || !finite(max) {
            return Err(BoundsError::NonFinite);
        }
        if min.x > max.x || min.y > max.y || min.z > max.z {
            return Err(BoundsError::Inverted);
        }
        Ok(Self { min, max })
    }

    /// 返回最小角点。
    pub const fn min(self) -> Vec3 {
        self.min
    }

    /// 返回最大角点。
    pub const fn max(self) -> Vec3 {
        self.max
    }

    fn to_rcmg(self) -> AABB {
        AABB::from_min_max(self.min, self.max)
    }

    fn intersects(self, other: Self) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
            && self.min.z <= other.max.z
            && self.max.z >= other.min.z
    }
}

/// 包围盒数值或方向错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundsError {
    /// 坐标必须是有限 f32。
    NonFinite,
    /// 任意轴的最小坐标大于最大坐标。
    Inverted,
    /// 射线查询方向不能为零；非单位方向保持原参数含义。
    ZeroDirection,
}

impl std::fmt::Display for BoundsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NonFinite => "包围盒坐标必须是有限f32",
            Self::Inverted => "包围盒各轴最小坐标必须小于或等于最大坐标",
            Self::ZeroDirection => "空间射线方向不能为零",
        })
    }
}

impl std::error::Error for BoundsError {}

/// BVH 构造或更新失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundsIndexError {
    /// 单次构造超过调用方预算。
    Budget { requested: usize, maximum: usize },
    /// refit 必须保留构建时的条目数量和索引映射。
    RefitCount { expected: usize, actual: usize },
}

impl std::fmt::Display for BoundsIndexError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Budget { requested, maximum } => {
                write!(formatter, "包围盒数{requested}超过索引预算{maximum}")
            }
            Self::RefitCount { expected, actual } => {
                write!(
                    formatter,
                    "BVH refit数量不匹配：期望{expected}，实际{actual}"
                )
            }
        }
    }
}

impl std::error::Error for BoundsIndexError {}

/// 保留拓扑和稳定输入索引，可跨多次查询并在条目数不变时 refit。
#[derive(Debug, Clone)]
pub struct BoundsIndex3 {
    index: BvhIndex<usize>,
    bounds: Vec<Bounds3>,
    limits: SpatialIndexLimits,
}

impl BoundsIndex3 {
    /// 使用 RCMG 默认 SAH 构造策略建立可复用索引。
    pub fn build(bounds: &[Bounds3], limits: SpatialIndexLimits) -> Result<Self, BoundsIndexError> {
        Self::build_with_options(bounds, BvhBuildOptions::default(), limits)
    }

    /// 使用显式叶节点大小/构造策略建立可复用索引。
    pub fn build_with_options(
        bounds: &[Bounds3],
        options: BvhBuildOptions,
        limits: SpatialIndexLimits,
    ) -> Result<Self, BoundsIndexError> {
        if bounds.len() > limits.max_bounds {
            return Err(BoundsIndexError::Budget {
                requested: bounds.len(),
                maximum: limits.max_bounds,
            });
        }
        let index = BvhIndex::build_with_options(
            bounds
                .iter()
                .enumerate()
                .map(|(index, bounds)| (index, bounds.to_rcmg())),
            options,
        );
        Ok(Self {
            index,
            bounds: bounds.to_vec(),
            limits,
        })
    }

    /// 返回 BVH 保守候选；叶节点范围可能带来假阳性。
    pub fn query_candidates(&self, query: Bounds3) -> Vec<usize> {
        self.index
            .query_intersections(&query.to_rcmg())
            .into_iter()
            .copied()
            .collect()
    }

    /// 返回精确包围盒重叠的稳定输入索引，结果按索引升序。
    pub fn query_intersections(&self, query: Bounds3) -> Vec<usize> {
        self.query_candidates(query)
            .into_iter()
            .filter(|index| self.bounds[*index].intersects(query))
            .collect()
    }

    /// 保持输入索引不变，更新包围盒并沿现有 BVH 拓扑 refit。
    pub fn refit(&mut self, bounds: &[Bounds3]) -> Result<(), BoundsIndexError> {
        if bounds.len() != self.index.len() {
            return Err(BoundsIndexError::RefitCount {
                expected: self.index.len(),
                actual: bounds.len(),
            });
        }
        if bounds.len() > self.limits.max_bounds {
            return Err(BoundsIndexError::Budget {
                requested: bounds.len(),
                maximum: self.limits.max_bounds,
            });
        }
        let updated = bounds
            .iter()
            .map(|bounds| bounds.to_rcmg())
            .collect::<Vec<_>>();
        self.index.refit(&updated).map_err(|error| match error {
            rcmg_spatial::BvhIndexError::BoundsCountMismatch { expected, actual } => {
                BoundsIndexError::RefitCount { expected, actual }
            }
        })?;
        self.bounds.clone_from_slice(bounds);
        Ok(())
    }

    /// 借用已建树拓扑；CPU与GPU的遍历表示能够沿用相同划分和输入索引。
    pub fn nodes(&self) -> &[BVHNode] {
        self.index.tree().nodes()
    }
    /// 返回索引条目数。
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// 索引是否为空。
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
}

fn finite(vector: Vec3) -> bool {
    vector.x.is_finite() && vector.y.is_finite() && vector.z.is_finite()
}

#[cfg(test)]
mod tests;
