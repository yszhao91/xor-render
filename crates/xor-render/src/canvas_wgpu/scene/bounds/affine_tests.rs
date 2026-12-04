//! 区间端点法独立对照旧八角点算法，保留实际浮点运算与有限边界合同。
use super::*;
use crate::canvas_wgpu::transforms::transform_point;
use xor_math::{Mat4, Vec4};

// 测试输入按 GPU 的列序构造，保持与八角点参考算法独立。
fn matrix_from_columns(columns: [[f32; 4]; 4]) -> Mat4 {
    let [x, y, z, w] = columns.map(|c| Vec4::new(c[0], c[1], c[2], c[3]));
    Mat4::from_cols(x, y, z, w)
}

#[test]
fn affine_interval_matches_all_eight_corners_with_offsets_mirrors_and_shear() {
    let object = CanvasSceneObject::new("reference", CanvasSceneShape::Cube);
    let mut seed = 0x1378_5acb_u32;
    let mut sample = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        ((seed % 20_001) as f32 - 10_000.0) / 700.0
    };
    for _ in 0..4096 {
        let lower = core::array::from_fn(|_| sample() * 31.0);
        let upper = core::array::from_fn(|axis| lower[axis] + sample().abs());
        let local = Aabb {
            minimum: lower,
            maximum: upper,
            occlusion_padding: None,
        };
        // 一般仿射矩阵覆盖 TRS 之外的剪切；平移最后相加，不采用中心/半径求和。
        let matrix = matrix_from_columns([
            [sample(), sample(), sample(), 0.0],
            [sample(), sample(), sample(), 0.0],
            [sample(), sample(), sample(), 0.0],
            [sample() * 1000.0, sample() * 1000.0, sample() * 1000.0, 1.0],
        ]);
        let reference = Aabb::from_points(local.corners().into_iter().map(|point| {
            let world = transform_point(matrix, point);
            [world.x, world.y, world.z]
        }))
        .unwrap();
        let actual = world_bounds_prepared(Some(local), matrix, &object)
            .unwrap()
            .unwrap();
        assert_eq!(
            (actual.minimum, actual.maximum),
            (reference.minimum, reference.maximum),
            "不能因不同累加顺序收缩世界边界"
        );
        assert_eq!(
            actual.occlusion_padding, None,
            "手工未知local盒不得继承raw顶点证书"
        );
    }
}

#[test]
fn affine_interval_rejects_nonfinite_inputs_and_keeps_extreme_finite_ranges() {
    let object = CanvasSceneObject::new("range", CanvasSceneShape::Cube);
    let mut local = Aabb {
        minimum: [-1.0; 3],
        maximum: [1.0; 3],
        occlusion_padding: None,
    };
    let matrix = matrix_from_columns([
        [-1e30, 0.0, 0.0, 0.0],
        [0.0, 1e-30, 0.0, 0.0],
        [0.0, 0.0, 2.0, 0.0],
        [1e30, -1.0, 3.0, 1.0],
    ]);
    let bound = world_bounds_prepared(Some(local), matrix, &object)
        .unwrap()
        .unwrap();
    assert_eq!(bound.minimum, [0.0, -1.0, 1.0]);
    assert_eq!(bound.maximum, [2e30, -1.0, 5.0]);
    local.minimum[1] = f32::NAN;
    assert!(world_bounds_prepared(Some(local), matrix, &object).is_err());
    local.minimum[1] = -1.0;
    local.maximum[2] = f32::INFINITY;
    assert!(world_bounds_prepared(Some(local), matrix, &object).is_err());
    assert!(
        world_bounds_prepared(None, matrix, &object)
            .unwrap()
            .is_none()
    );
}

// 冻结E30 bounds.rs SHA256 0673e6de82100c755cff4302f2e9e0c3a6c644ceadeb8bc16ffbb6026e5b76c9。
// 保留原矩阵Vec/整数游标/独立身份与数值验证；只在同二进制CPU消融测试编译。
impl SceneBounds {
    pub(in crate::canvas_wgpu::scene) fn plan_delta_frozen(
        &self,
        scene: &CanvasSceneSnapshot,
        indices: &[usize],
        transforms: &[(usize, [[f32; 4]; 4])],
    ) -> Result<Option<BoundsChanges>, CanvasRenderError> {
        debug_assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));
        debug_assert!(transforms.windows(2).all(|pair| pair[0].0 < pair[1].0));
        let indices = indices.iter();
        let mut writes = Vec::with_capacity(indices.size_hint().0);
        let mut prepared = 0;
        for &index in indices {
            let Some(record) = self.records.get(index) else {
                return Ok(None);
            };
            let Some(object) = scene
                .objects
                .get(index)
                .filter(|object| object.id == record.id)
            else {
                return Ok(None);
            };
            if record.pose != pose(object) {
                while transforms
                    .get(prepared)
                    .is_some_and(|entry| entry.0 < index)
                {
                    prepared += 1;
                }
                let bound = if let Some((_, matrix)) =
                    transforms.get(prepared).filter(|entry| entry.0 == index)
                {
                    let [x, y, z, w] = matrix.map(|column| {
                        xor_math::Vec4::new(column[0], column[1], column[2], column[3])
                    });
                    world_bounds_prepared(record.local, Mat4::from_cols(x, y, z, w), object)?
                } else {
                    world_bounds(record.local, object)?
                };
                writes.push((index, pose(object), bound));
            }
        }
        Ok(Some(BoundsChanges {
            writes,
            local_writes: Vec::new(),
            hlod: None,
        }))
    }
}

impl BoundsChanges {
    pub(in crate::canvas_wgpu::scene) fn assert_same(&self, other: &Self) {
        assert!(self.writes == other.writes, "来源、位姿与每项边界均须一致");
    }

    pub(in crate::canvas_wgpu::scene) fn planned_capacity_bytes(&self) -> usize {
        self.writes.capacity() * std::mem::size_of::<(usize, Pose, Option<Aabb>)>()
    }
}
