//! 仅适配原RCMG射线遍历与容量合同，不另建树或复制遍历算法。
use super::*;

impl BoundsIndex3 {
    /// 原BVH的射线保守候选，按稳定输入索引排序；有限段/精确图元由消费者精筛。
    /// 方向无需归一化，但必须有限且非零，不用固定epsilon误杀小尺度方向。
    pub fn query_ray_candidates(
        &self,
        origin: Vec3,
        direction: Vec3,
    ) -> Result<Vec<usize>, BoundsError> {
        if !finite(origin) || !finite(direction) {
            return Err(BoundsError::NonFinite);
        }
        if direction == Vec3::ZERO {
            return Err(BoundsError::ZeroDirection);
        }
        // 本门面构建时ID固定为输入序号，直接借原BVH结果，避免ID→引用→ID三次Vec。
        Ok(self.index.tree().traverse_ray(origin, direction))
    }

    /// 原索引和门面保留的真实堆容量；不重复计调用方共享的几何Arc载荷。
    pub fn capacity_bytes(&self) -> u64 {
        self.index
            .capacity_bytes()
            .saturating_add(self.bounds.capacity() as u64 * std::mem::size_of::<Bounds3>() as u64)
    }

    /// 中位数构建的保守峰值，包括调用方bounds、unzip临时表、排序暂存与最终树。
    /// 只适用显式Median策略；先按此准入，再以capacity_bytes登记最终常驻量。
    pub fn median_build_capacity_bound(count: usize) -> Option<u64> {
        if count == 0 {
            return Some(0);
        }
        let count = u64::try_from(count).ok()?;
        let nodes = count.checked_mul(2)?.checked_sub(1)?;
        // unzip可增长的容器按两倍容量计，最小分配四项；其余Vec长度已明确。
        let entries = count.max(4);
        let per_entry = 2 * std::mem::size_of::<Bounds3>() as u64
            + 3 * std::mem::size_of::<AABB>() as u64
            + 6 * std::mem::size_of::<usize>() as u64;
        entries
            .checked_mul(per_entry)?
            .checked_add(nodes.checked_mul(std::mem::size_of::<BVHNode>() as u64)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_candidates_keep_tiny_directions_and_parallel_boundary_hits() {
        let bounds = (0..128)
            .map(|i| {
                let x = i as f32 * 2.;
                Bounds3::new(Vec3::new(x, 0., 0.), Vec3::new(x + 1., 1., 0.)).unwrap()
            })
            .collect::<Vec<_>>();
        let tree = BoundsIndex3::build_with_options(
            &bounds,
            BvhBuildOptions {
                max_leaf_size: 4,
                strategy: BvhBuildStrategy::Median,
            },
            SpatialIndexLimits {
                max_bounds: bounds.len(),
            },
        )
        .unwrap();
        let hits = tree
            .query_ray_candidates(Vec3::new(40., 0., 1.), Vec3::new(0., 0., -1.0e-12))
            .unwrap();
        assert!(hits.contains(&20));
        assert!(hits.len() <= 4);
        assert!(
            tree.query_ray_candidates(Vec3::new(40., -1., 1.), Vec3::new(0., 0., -1.))
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            tree.query_ray_candidates(Vec3::ZERO, Vec3::ZERO),
            Err(BoundsError::ZeroDirection)
        );
        assert_eq!(
            tree.query_ray_candidates(Vec3::splat(f32::NAN), Vec3::ONE),
            Err(BoundsError::NonFinite)
        );
        assert!(tree.capacity_bytes() > 0);
        assert!(
            tree.capacity_bytes()
                <= BoundsIndex3::median_build_capacity_bound(bounds.len()).unwrap()
        );
    }
}
