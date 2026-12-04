//! 空间排序与保守包围体；排序只影响拓扑，不改变最终覆盖顺序。
use super::SpatialNode;
use crate::canvas_wgpu::scene::bounds::SceneAabb;

pub(super) fn morton(bound: Option<SceneAabb>, scene: Option<SceneAabb>) -> u32 {
    let (Some(bound), Some(scene)) = (bound, scene) else {
        return u32::MAX;
    };
    let coordinates: [u32; 3] = core::array::from_fn(|axis| {
        let min = f64::from(scene.minimum[axis]);
        let span = f64::from(scene.maximum[axis]) - min;
        let center = f64::from(bound.minimum[axis]) * 0.5 + f64::from(bound.maximum[axis]) * 0.5;
        if span > 0.0 {
            (((center - min) / span).clamp(0.0, 1.0) * 1023.0) as u32
        } else {
            0
        }
    });
    let mut code = 0;
    for bit in 0..10 {
        for (axis, coordinate) in coordinates.iter().enumerate() {
            code |= ((coordinate >> bit) & 1) << (bit * 3 + axis);
        }
    }
    code
}

pub(super) fn leaf(
    first: u32,
    end: u32,
    bounds: impl Iterator<Item = Option<SceneAabb>>,
) -> SpatialNode {
    let mut result = SpatialNode {
        minimum: [0.0; 4],
        maximum: [0.0; 4],
        links: [u32::MAX, u32::MAX, first, end],
    };
    let mut merged: Option<SceneAabb> = None;
    let mut unknown = false;
    for bound in bounds {
        match bound {
            Some(bound) => {
                merged = Some(match merged {
                    Some(old) => SceneAabb {
                        minimum: core::array::from_fn(|axis| {
                            old.minimum[axis].min(bound.minimum[axis])
                        }),
                        maximum: core::array::from_fn(|axis| {
                            old.maximum[axis].max(bound.maximum[axis])
                        }),
                        occlusion_padding: None,
                    },
                    None => bound,
                })
            }
            None => unknown = true,
        }
    }
    if let Some(merged) = merged {
        result.minimum[..3].copy_from_slice(&merged.minimum);
        result.maximum[..3].copy_from_slice(&merged.maximum);
        result.minimum[3] = if unknown { 0.0 } else { 1.0 };
    }
    result
}

pub(super) fn parent(index: usize, a: SpatialNode, b: SpatialNode) -> SpatialNode {
    let mut result = SpatialNode {
        minimum: [0.0; 4],
        maximum: [0.0; 4],
        links: [
            (index * 2) as u32,
            (index * 2 + 1) as u32,
            a.links[2],
            b.links[3],
        ],
    };
    let a_empty = a.links[2] == a.links[3];
    let b_empty = b.links[2] == b.links[3];
    if a_empty {
        result.minimum = b.minimum;
        result.maximum = b.maximum;
    } else if b_empty {
        result.minimum = a.minimum;
        result.maximum = a.maximum;
    } else {
        for axis in 0..3 {
            result.minimum[axis] = a.minimum[axis].min(b.minimum[axis]);
            result.maximum[axis] = a.maximum[axis].max(b.maximum[axis]);
        }
        result.minimum[3] = if a.minimum[3] != 0.0 && b.minimum[3] != 0.0 {
            1.0
        } else {
            0.0
        };
    }
    result
}
