//! 选择中的元件线框及参数手柄。视口绘制和点选调用同一几何生成入口。
use super::{
    Vec2, Vec3,
    ink::{Drawing, Ink},
};
use crate::{
    canvas_scene::{
        CanvasEditorGuideSelection, CanvasGuideProperty as Property, CanvasLightKind,
        CanvasProjection, CanvasSceneLight, CanvasSceneSnapshot,
    },
    canvas_wgpu::{interaction::InteractionCamera, views::ViewCamera},
};

mod frustum;
mod volumes;

const GOLD: Ink = [1., 0.79, 0.32, 1.];
const BLUE: Ink = [0.38, 0.89, 1., 1.];

#[derive(Debug, Clone, Copy)]
pub(in crate::canvas_wgpu) struct Handle {
    pub property: Property,
    point: Vec2,
    derivative: Vec2,
}
impl Handle {
    pub fn delta(self, start: [f32; 2], end: [f32; 2], extent: [f32; 2]) -> Option<f32> {
        let [x, y] = extent;
        let movement = Vec2::new((end[0] - start[0]) * x, (end[1] - start[1]) * y);
        let delta = movement.dot(self.derivative) / self.derivative.length_squared();
        delta.is_finite().then_some(delta)
    }
}

struct Projector<'a, C> {
    camera: C,
    extent: [f32; 2],
    ink: Option<&'a mut Drawing>,
    handles: Vec<Handle>,
}
impl<C: InteractionCamera> Projector<'_, C> {
    fn project(&self, p: Vec3) -> Option<Vec2> {
        let [x, y] = self.extent;
        let [u, v] = self.camera.project(p, x / y)?;
        Some(Vec2::new(u * x, v * y))
    }
    fn line(&mut self, a: Vec3, b: Vec3, width: f32, color: Ink) {
        if self.ink.is_some() {
            if let (Some(a), Some(b)) = (self.project(a), self.project(b)) {
                self.ink.as_deref_mut().unwrap().line(a, b, width, color);
            }
        }
    }
    fn mark(&mut self, position: Vec3, color: Ink) {
        if let (Some(point), Some(drawing)) = (self.project(position), self.ink.as_deref_mut()) {
            drawing.circle(point, 4., 1.8, color);
        }
    }
    fn handle(
        &mut self,
        property: Property,
        step: f32,
        samples: impl IntoIterator<Item = (Vec3, Vec3)>,
        color: Ink,
    ) {
        let [w, h] = self.extent;
        let best = samples
            .into_iter()
            .filter_map(|(p, next)| {
                let point = self.project(p)?;
                if point.x < 8. || point.y < 8. || point.x > w - 8. || point.y > h - 8. {
                    return None;
                }
                let d = self.project(next)? - point;
                let length = d.length_squared();
                (length.is_finite() && length >= 0.04).then_some((
                    length,
                    Handle {
                        property,
                        point,
                        derivative: d / step,
                    },
                ))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, mut handle)) = best {
            let anchor = handle.point;
            // 紧邻参数沿拖动方向的法线分开，并保留指向真实锚点的引线。
            if self
                .handles
                .iter()
                .any(|h| (h.point - anchor).length_squared() < 256.)
            {
                let d = handle.derivative.normalize_or_zero();
                let perpendicular = Vec2::new(-d.y, d.x);
                for offset in [18., -18., 36., -36.] {
                    let point = anchor + perpendicular * offset;
                    if point.x >= 8.
                        && point.x <= w - 8.
                        && point.y >= 8.
                        && point.y <= h - 8.
                        && self
                            .handles
                            .iter()
                            .all(|h| (h.point - point).length_squared() >= 256.)
                    {
                        handle.point = point;
                        break;
                    }
                }
            }
            if let Some(drawing) = self.ink.as_deref_mut() {
                let center = handle.point;
                if center != anchor {
                    drawing.line(anchor, center, 1., color);
                }
                drawing.square(center, 6., color);
                drawing.circle(center, 2.1, 3., [0.10, 0.15, 0.22, 1.]);
            }
            self.handles.push(handle);
        }
    }
}

pub(in crate::canvas_wgpu) fn hit(
    camera: impl InteractionCamera,
    extent: [f32; 2],
    scene: &CanvasSceneSnapshot,
    selection: &CanvasEditorGuideSelection,
    pointer: [f32; 2],
) -> Option<Handle> {
    if !selection.editable {
        return None;
    }
    let p = Vec2::new(pointer[0] * extent[0], pointer[1] * extent[1]);
    let mut layout = Projector {
        camera,
        extent,
        ink: None,
        handles: Vec::new(),
    };
    layout.parameter_guides(scene, selection);
    layout
        .handles
        .into_iter()
        .filter_map(|h| {
            let distance = (h.point - p).length_squared();
            (distance <= 72.).then_some((distance, h))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, h)| h)
}

pub(in crate::canvas_wgpu) fn available(
    scene: &CanvasSceneSnapshot,
    selection: &CanvasEditorGuideSelection,
    property: Property,
) -> bool {
    if !selection.editable {
        return false;
    }
    match property {
        Property::LightRange | Property::SpotOuterAngle => {
            light(scene, selection).is_some_and(|l| {
                l.kind != CanvasLightKind::Directional
                    && (property != Property::SpotOuterAngle || l.kind == CanvasLightKind::Spot)
            })
        }
        Property::CameraFov => selection
            .camera
            .is_some_and(|c| matches!(c.projection, CanvasProjection::Perspective { .. })),
        Property::CameraOrthoSize => selection
            .camera
            .is_some_and(|c| matches!(c.projection, CanvasProjection::Orthographic { .. })),
        Property::CameraNear | Property::CameraFar => selection.camera.is_some(),
    }
}

pub(super) fn draw(
    drawing: &mut Drawing,
    camera: ViewCamera,
    extent: [f32; 2],
    scene: &CanvasSceneSnapshot,
    selection: &CanvasEditorGuideSelection,
) -> Vec<crate::canvas_scene::CanvasGuideHandleObservation> {
    let mut layout = Projector {
        camera,
        extent,
        ink: Some(drawing),
        handles: Vec::new(),
    };
    layout.parameter_guides(scene, selection);
    layout.volumes(selection);
    layout
        .handles
        .into_iter()
        .map(|h| {
            let d = h.derivative.normalize_or_zero();
            crate::canvas_scene::CanvasGuideHandleObservation {
                property: h.property,
                normalized: [h.point.x / extent[0], h.point.y / extent[1]],
                drag_direction: [d.x, d.y],
            }
        })
        .collect()
}

fn light<'a>(
    scene: &'a CanvasSceneSnapshot,
    selection: &CanvasEditorGuideSelection,
) -> Option<&'a CanvasSceneLight> {
    scene
        .lights
        .iter()
        .find(|l| l.id == selection.entity_id && !l.headlight)
}

impl<C: InteractionCamera> Projector<'_, C> {
    fn parameter_guides(
        &mut self,
        scene: &CanvasSceneSnapshot,
        selection: &CanvasEditorGuideSelection,
    ) {
        if let Some(light) = light(scene, selection) {
            self.light(light, selection.editable);
        }
        if let Some(camera) = selection.camera {
            self.frustum(camera, selection.editable);
        }
    }
}

fn v([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

/// 远边界在大尺度下压缩成可编辑预览，近处按真实距离显示。单调，导数连续。
fn displayed(distance: f32) -> f32 {
    if distance <= 8. {
        distance
    } else {
        8. + 8. * ((distance - 8.) / 8.).ln_1p()
    }
}
