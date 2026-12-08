//! 米制场景辅助物：复用内置几何和同一生产帧，不进入作者选择或阴影。
use super::{CanvasInteractionRole, CanvasSceneObject, CanvasSceneShape};

/// 辅助物参数未获准；不截断范围或悄悄增大预算。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasHelperError {
    /// 参数非有限、距离非正或边界倒置。
    InvalidInput,
    /// 所需辅助段超过调用方预算。
    Capacity,
}
/// 网格参数。所有长度为m；水平面为XZ，Y为高度。
#[derive(Debug, Clone, Copy)]
pub struct CanvasGridHelper {
    /// 网格中心，m。
    pub origin_m: [f32; 3],
    /// 原点两侧的完整格数。
    pub half_cells: u32,
    /// 相邻网格间距，m。
    pub spacing_m: f32,
    /// 辅助线实体宽度，m；不是屏幕像素宽度。
    pub line_width_m: f32,
    /// 总辅助段预算。
    pub max_segments: usize,
}
impl CanvasGridHelper {
    /// 生成仅供显示的XZ网格。调用者提供稳定命名空间，不修改原作者对象。
    pub fn objects(self, namespace: &str) -> Result<Vec<CanvasSceneObject>, CanvasHelperError> {
        let cells = self.half_cells as usize;
        let count = cells
            .checked_mul(2)
            .and_then(|n| n.checked_add(1))
            .and_then(|n| n.checked_mul(2))
            .ok_or(CanvasHelperError::Capacity)?;
        if count > self.max_segments {
            return Err(CanvasHelperError::Capacity);
        }
        let extent = self.half_cells as f32 * self.spacing_m;
        if !valid(self.origin_m, self.spacing_m, self.line_width_m)
            || self.half_cells == 0
            || !(2. * extent).is_finite()
        {
            return Err(CanvasHelperError::InvalidInput);
        }
        let mut objects = Vec::new();
        objects
            .try_reserve_exact(count)
            .map_err(|_| CanvasHelperError::Capacity)?;
        for i in 0..count / 2 {
            let offset = (i as f32 - self.half_cells as f32) * self.spacing_m;
            let color = if i == cells { [0.45; 3] } else { [0.24; 3] };
            for axis in [0, 2] {
                let mut position = self.origin_m;
                position[2 - axis] += offset;
                let mut scale = [self.line_width_m; 3];
                scale[axis] = 2. * extent;
                objects.push(bar(
                    format!("{namespace}/grid/{axis}/{i}"),
                    position,
                    scale,
                    color,
                )?);
            }
        }
        Ok(objects)
    }
}
/// 原点至正XYZ方向的红/绿/蓝轴；长度与宽度均为m。
pub fn canvas_axes_helper(
    namespace: &str,
    origin_m: [f32; 3],
    length_m: f32,
    width_m: f32,
) -> Result<Vec<CanvasSceneObject>, CanvasHelperError> {
    if !valid(origin_m, length_m, width_m) {
        return Err(CanvasHelperError::InvalidInput);
    }
    let mut objects = Vec::with_capacity(3);
    for axis in 0..3 {
        let mut position = origin_m;
        position[axis] += length_m * 0.5;
        let mut scale = [width_m; 3];
        scale[axis] = length_m;
        let mut color = [0.08; 3];
        color[axis] = 0.9;
        objects.push(bar(
            format!("{namespace}/axis/{axis}"),
            position,
            scale,
            color,
        )?);
    }
    Ok(objects)
}
/// 为原Geometry AABB生成边框；bounds必须已处于实际世界m坐标。
/// 体积框12条、平面框4条、线段框1条、点框无边，不重复生成退化边。
pub fn canvas_bounds_helper(
    namespace: &str,
    bounds: &rcmg_geometry::AABB,
    width_m: f32,
) -> Result<Vec<CanvasSceneObject>, CanvasHelperError> {
    let min = [bounds.min.x, bounds.min.y, bounds.min.z];
    let max = [bounds.max.x, bounds.max.y, bounds.max.z];
    if !valid(min, 1., width_m)
        || !max.into_iter().all(f32::is_finite)
        || (0..3).any(|i| min[i] > max[i])
    {
        return Err(CanvasHelperError::InvalidInput);
    }
    let mut objects = Vec::with_capacity(12);
    for axis in 0..3 {
        if min[axis] == max[axis] {
            continue;
        }
        for corner in 0..4 {
            if (0..3)
                .filter(|&i| i != axis)
                .enumerate()
                .any(|(bit, other)| min[other] == max[other] && corner & (1 << bit) != 0)
            {
                continue;
            }
            let mut position = min;
            let mut scale = [width_m; 3];
            position[axis] = min[axis] + (max[axis] - min[axis]) * 0.5;
            scale[axis] = max[axis] - min[axis];
            for (bit, other) in (0..3).filter(|&i| i != axis).enumerate() {
                position[other] = if corner & (1 << bit) == 0 {
                    min[other]
                } else {
                    max[other]
                };
            }
            objects.push(bar(
                format!("{namespace}/bounds/{axis}/{corner}"),
                position,
                scale,
                [0.95, 0.65, 0.08],
            )?);
        }
    }
    Ok(objects)
}
fn valid(position: [f32; 3], length: f32, width: f32) -> bool {
    position.into_iter().all(f32::is_finite)
        && length.is_finite()
        && length > 0.
        && width.is_finite()
        && width > 0.
}
fn bar(
    id: String,
    position: [f32; 3],
    scale: [f32; 3],
    color: [f32; 3],
) -> Result<CanvasSceneObject, CanvasHelperError> {
    if !position.into_iter().chain(scale).all(f32::is_finite) {
        return Err(CanvasHelperError::InvalidInput);
    }
    let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Cube);
    object.position = position;
    object.scale = scale;
    object.selectable = false;
    object.cast_shadows = false;
    object.interaction_role = CanvasInteractionRole::DisplayHelper;
    object.material.use_inline = true;
    object.material.inline_surface.base_color = [color[0], color[1], color[2], 1.];
    object.material.inline_surface.roughness = 1.;
    Ok(object)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grid_preserves_meter_scale_and_excludes_author_selection_and_shadows() {
        let options = CanvasGridHelper {
            origin_m: [0., -1., 0.],
            half_cells: 2,
            spacing_m: 0.5,
            line_width_m: 0.01,
            max_segments: 10,
        };
        let objects = options.objects("test").unwrap();
        assert_eq!(objects.len(), 10);
        assert_eq!(objects[0].scale, [2., 0.01, 0.01]);
        assert_eq!(objects[0].position, [0., -1., -1.]);
        assert!(objects.iter().all(|o| !o.selectable
            && !o.cast_shadows
            && !o.interaction_role.allows_picking()
            && !o.interaction_role.is_surface()));
        assert!(matches!(
            CanvasGridHelper {
                max_segments: 9,
                ..options
            }
            .objects("test"),
            Err(CanvasHelperError::Capacity)
        ));
        assert!(matches!(
            CanvasGridHelper {
                spacing_m: f32::NAN,
                ..options
            }
            .objects("test"),
            Err(CanvasHelperError::InvalidInput)
        ));
    }
    #[test]
    fn axes_have_stable_ids_and_original_metric_positions() {
        let axes = canvas_axes_helper("test", [2., 3., 4.], 2., 0.02).unwrap();
        assert_eq!(axes[1].id, "test/axis/1");
        assert_eq!(axes[1].position, [2., 4., 4.]);
        assert_eq!(axes[1].scale, [0.02, 2., 0.02]);
        assert!(canvas_axes_helper("test", [f32::INFINITY, 0., 0.], 1., 0.01).is_err());
    }
    #[test]
    fn bounds_handle_volumes_planes_lines_and_invalid_ranges() {
        use rcmg_core::XYZ;
        use rcmg_geometry::AABB;
        for (max, count) in [
            ([2., 3., 4.], 12),
            ([2., 3., 0.], 4),
            ([2., 0., 0.], 1),
            ([0.; 3], 0),
        ] {
            let bounds = AABB::from_min_max(XYZ::ZERO, XYZ::new(max[0], max[1], max[2]));
            let edges = canvas_bounds_helper("test", &bounds, 0.01).unwrap();
            assert_eq!(edges.len(), count);
            assert!(edges
                .iter()
                .all(|e| e.scale.iter().all(|v| v.is_finite() && *v > 0.)));
        }
        let invalid = AABB::from_min_max(XYZ::new(1., 0., 0.), XYZ::ZERO);
        assert!(canvas_bounds_helper("test", &invalid, 0.01).is_err());
        assert!(canvas_bounds_helper("test", &AABB::EMPTY, 0.01).is_err());
        assert!(canvas_axes_helper("test", [f32::MAX, 0., 0.], f32::MAX, 0.01).is_err());
        assert!(CanvasGridHelper {
            origin_m: [0.; 3],
            half_cells: u32::MAX,
            spacing_m: 0.5,
            line_width_m: 0.01,
            max_segments: 22
        }
        .objects("test")
        .is_err());
    }
}
