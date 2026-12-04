use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use crate::canvas_wgpu::interaction::InteractionCamera;
use crate::canvas_wgpu::{object_transform, transform_point};

use super::{semantic_pick_point, vec3};
pub(in crate::canvas_wgpu::interaction) fn pick_objects_in_rect(
    camera: impl InteractionCamera,
    scene: &CanvasSceneSnapshot,
    start: [f32; 2],
    end: [f32; 2],
    aspect_ratio: f32,
) -> Vec<&CanvasSceneObject> {
    let selection = ScreenRect::from_points(start, end);
    let crossing = end[0] < start[0];
    scene
        .objects
        .iter()
        .filter(|object| super::super::eligible(scene, object, camera.mask()))
        .filter(|object| {
            if let Some(point) = semantic_pick_point(object) {
                return camera
                    .project(vec3(point), aspect_ratio)
                    .is_some_and(|point| selection.contains(point));
            }
            if object.pick_path.len() >= 2 {
                let projected = object
                    .pick_path
                    .iter()
                    .filter_map(|point| camera.project(vec3(*point), aspect_ratio))
                    .collect::<Vec<_>>();
                return if crossing {
                    projected
                        .windows(2)
                        .any(|segment| selection.intersects_segment(segment[0], segment[1]))
                } else {
                    !projected.is_empty()
                        && projected.iter().all(|point| selection.contains(*point))
                };
            }
            if !object.pick_triangles.is_empty() {
                let transform = object_transform(object);
                let projected = object
                    .pick_triangles
                    .iter()
                    .filter_map(|triangle| {
                        Some([
                            camera
                                .project(transform_point(transform, triangle[0]), aspect_ratio)?,
                            camera
                                .project(transform_point(transform, triangle[1]), aspect_ratio)?,
                            camera
                                .project(transform_point(transform, triangle[2]), aspect_ratio)?,
                        ])
                    })
                    .collect::<Vec<_>>();
                return if crossing {
                    projected
                        .iter()
                        .any(|triangle| selection.intersects_triangle(*triangle))
                } else {
                    !projected.is_empty()
                        && projected
                            .iter()
                            .flatten()
                            .all(|point| selection.contains(*point))
                };
            }
            projected_object_bounds(camera, object, aspect_ratio).is_some_and(|bounds| {
                if crossing {
                    selection.overlaps(bounds)
                } else {
                    selection.contains_rect(bounds)
                }
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct ScreenRect {
    min: [f32; 2],
    max: [f32; 2],
}

impl ScreenRect {
    fn from_points(left: [f32; 2], right: [f32; 2]) -> Self {
        Self {
            min: [left[0].min(right[0]), left[1].min(right[1])],
            max: [left[0].max(right[0]), left[1].max(right[1])],
        }
    }

    fn contains(self, point: [f32; 2]) -> bool {
        point[0] >= self.min[0]
            && point[0] <= self.max[0]
            && point[1] >= self.min[1]
            && point[1] <= self.max[1]
    }

    fn contains_rect(self, other: Self) -> bool {
        self.contains(other.min) && self.contains(other.max)
    }

    fn overlaps(self, other: Self) -> bool {
        self.min[0] <= other.max[0]
            && self.max[0] >= other.min[0]
            && self.min[1] <= other.max[1]
            && self.max[1] >= other.min[1]
    }

    fn intersects_segment(self, start: [f32; 2], end: [f32; 2]) -> bool {
        if self.contains(start) || self.contains(end) {
            return true;
        }
        let bounds = Self::from_points(start, end);
        if !self.overlaps(bounds) {
            return false;
        }
        let edges = [
            (self.min, [self.max[0], self.min[1]]),
            ([self.max[0], self.min[1]], self.max),
            (self.max, [self.min[0], self.max[1]]),
            ([self.min[0], self.max[1]], self.min),
        ];
        edges
            .into_iter()
            .any(|(edge_start, edge_end)| segments_intersect(start, end, edge_start, edge_end))
    }

    fn intersects_triangle(self, triangle: [[f32; 2]; 3]) -> bool {
        if triangle.into_iter().any(|point| self.contains(point)) {
            return true;
        }
        let triangle_edges = [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ];
        let rectangle_edges = [
            (self.min, [self.max[0], self.min[1]]),
            ([self.max[0], self.min[1]], self.max),
            (self.max, [self.min[0], self.max[1]]),
            ([self.min[0], self.max[1]], self.min),
        ];
        triangle_edges.into_iter().any(|triangle_edge| {
            rectangle_edges.into_iter().any(|rectangle_edge| {
                segments_intersect(
                    triangle_edge.0,
                    triangle_edge.1,
                    rectangle_edge.0,
                    rectangle_edge.1,
                )
            })
        }) || [
            self.min,
            [self.max[0], self.min[1]],
            self.max,
            [self.min[0], self.max[1]],
        ]
        .into_iter()
        .any(|point| point_in_triangle(point, triangle))
    }
}

fn projected_object_bounds(
    camera: impl InteractionCamera,
    object: &CanvasSceneObject,
    aspect_ratio: f32,
) -> Option<ScreenRect> {
    let half = match object.shape {
        CanvasSceneShape::Cube | CanvasSceneShape::Plane => [
            object.scale[0].abs() * 0.5,
            object.scale[1].abs() * 0.5,
            object.scale[2].abs() * 0.5,
        ],
        CanvasSceneShape::Sphere => object.scale.map(f32::abs),
    };
    let mut points = Vec::with_capacity(8);
    for x in [-half[0], half[0]] {
        for y in [-half[1], half[1]] {
            for z in [-half[2], half[2]] {
                if let Some(point) = camera.project(
                    vec3([
                        object.position[0] + x,
                        object.position[1] + y,
                        object.position[2] + z,
                    ]),
                    aspect_ratio,
                ) {
                    points.push(point);
                }
            }
        }
    }
    let first = *points.first()?;
    Some(points.into_iter().fold(
        ScreenRect {
            min: first,
            max: first,
        },
        |mut bounds, point| {
            bounds.min[0] = bounds.min[0].min(point[0]);
            bounds.min[1] = bounds.min[1].min(point[1]);
            bounds.max[0] = bounds.max[0].max(point[0]);
            bounds.max[1] = bounds.max[1].max(point[1]);
            bounds
        },
    ))
}

fn segments_intersect(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    fn side(a: [f32; 2], b: [f32; 2], point: [f32; 2]) -> f32 {
        (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
    }
    let ab_c = side(a, b, c);
    let ab_d = side(a, b, d);
    let cd_a = side(c, d, a);
    let cd_b = side(c, d, b);
    ab_c * ab_d <= 0.0 && cd_a * cd_b <= 0.0
}

fn point_in_triangle(point: [f32; 2], triangle: [[f32; 2]; 3]) -> bool {
    let side = |a: [f32; 2], b: [f32; 2]| {
        (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
    };
    let values = [
        side(triangle[0], triangle[1]),
        side(triangle[1], triangle[2]),
        side(triangle[2], triangle[0]),
    ];
    values.iter().all(|value| *value >= -1.0e-6) || values.iter().all(|value| *value <= 1.0e-6)
}
