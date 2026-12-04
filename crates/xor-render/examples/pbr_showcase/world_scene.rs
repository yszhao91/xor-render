//! 可选的世界作者位置装配；局部模型/方向/Shader与原展示保持同一生产源。
use super::runner::ShowcaseView;
use serde_json::{json, Value};
use xor_render::{
    canvas::{RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasSceneCamera, CanvasSceneSnapshot},
    canvas_world::{CanvasWorldFrame, CanvasWorldSceneSnapshot},
};

/// 示例宿主持有 f64 世界源；renderer 内只保局部快照与对应框架。
pub(super) struct WorldPlacement {
    frame: CanvasWorldFrame,
    source: CanvasWorldSceneSnapshot,
    source_roundtrip: SourceRoundtrip,
}

impl WorldPlacement {
    pub(super) fn new(
        frame: CanvasWorldFrame,
        local: &CanvasSceneSnapshot,
        views: &[ShowcaseView],
    ) -> Result<Self, String> {
        let position = |point| placed(frame, point);
        let source = CanvasWorldSceneSnapshot {
            terrain_bindings: Vec::new(),
            particle_emitters: Vec::new(),
            objects: local
                .objects
                .iter()
                .cloned()
                .map(|object| {
                    let origin = position(object.position);
                    let path = object.pick_path.iter().copied().map(position).collect();
                    object.with_coordinates(origin, path)
                })
                .collect(),
            lights: local
                .lights
                .iter()
                .cloned()
                .map(|light| {
                    let origin = position(light.position);
                    light.with_position(origin)
                })
                .collect(),
            camera: local.camera.map(|camera| placed_camera(frame, camera)),
            environment: local.environment.clone(),
            hlod_groups: local.hlod_groups.clone(),
            reflection_probes: local
                .reflection_probes
                .iter()
                .cloned()
                .map(|probe| {
                    let origin = position(probe.position);
                    probe.with_position(origin)
                })
                .collect(),
        };
        let localized = frame.localize(&source).map_err(|error| error.to_string())?;
        let mut source_roundtrip = SourceRoundtrip::new();
        for (before, after) in local.objects.iter().zip(&localized.objects) {
            let label = format!("objects[{}]", before.id);
            source_roundtrip.position(
                &format!("{label}.position"),
                before.position,
                after.position,
            );
            for (index, (before, after)) in
                before.pick_path.iter().zip(&after.pick_path).enumerate()
            {
                source_roundtrip.position(&format!("{label}.pick_path[{index}]"), *before, *after);
            }
        }
        for (before, after) in local.lights.iter().zip(&localized.lights) {
            source_roundtrip.position(
                &format!("lights[{}].position", before.id),
                before.position,
                after.position,
            );
        }
        if let (Some(before), Some(after)) = (local.camera, localized.camera) {
            source_roundtrip.camera("scene.camera", before, after);
        }
        for view in views {
            let localized = frame
                .local_camera(placed_camera(frame, view.camera))
                .map_err(|error| error.to_string())?;
            source_roundtrip.camera(
                &format!("views[{}].camera", view.label),
                view.camera,
                localized,
            );
        }
        Ok(Self {
            frame,
            source,
            source_roundtrip,
        })
    }
    pub(super) const fn frame(&self) -> CanvasWorldFrame {
        self.frame
    }
    pub(super) fn source(&self) -> &CanvasWorldSceneSnapshot {
        &self.source
    }

    pub(super) fn request(&self, local: &RenderCanvasRequest) -> RenderCanvasRequest<f64> {
        RenderCanvasRequest {
            id: local.id.clone(),
            rect: local.rect,
            profile: local.profile,
            clear_color: local.clear_color,
            auxiliary_outputs: local.auxiliary_outputs,
            view_camera: local.view_camera.map(|view| RenderViewCamera {
                camera: placed_camera(self.frame, view.camera),
                cut_revision: view.cut_revision,
                visibility_distance: view.visibility_distance,
            }),
        }
    }
    pub(super) fn summary(&self) -> Value {
        json!({
            "origin":self.frame.origin(), "maximum_local_error":self.frame.maximum_local_error(),
            "entry":"set_world_scene / render_world_frame / submit_frame",
            "source_objects":self.source.objects.len(), "source_lights":self.source.lights.len(),
            "source_roundtrip":self.source_roundtrip,
            "scope":"原f32局部模型放置为f64世界作者位置；不恢复glTF源中已丢失的精度；不是自动流送/逐view相对坐标/Reverse-Z验收",
        })
    }
    pub(super) fn report(&self, local: &RenderCanvasRequest) -> Value {
        json!({"frame":self.summary(),"author_camera":self.request(local).view_camera})
    }
}

/// 只保留冷转换的诊断；f64 source仍是后续世界与局部对照的唯一位置权威。
#[derive(serde::Serialize)]
struct SourceRoundtrip {
    bit_exact: bool,
    compared_components: usize,
    max_abs_delta: f64,
    differences: Vec<PositionDifference>,
}

#[derive(serde::Serialize)]
struct PositionDifference {
    location: String,
    axis: usize,
    source_value: f32,
    localized_value: f32,
    source_bits: String,
    localized_bits: String,
    abs_delta: f64,
}

impl SourceRoundtrip {
    fn new() -> Self {
        Self {
            bit_exact: true,
            compared_components: 0,
            max_abs_delta: 0.0,
            differences: Vec::new(),
        }
    }

    fn position(&mut self, location: &str, before: [f32; 3], after: [f32; 3]) {
        self.compared_components += 3;
        for axis in 0..3 {
            let abs_delta = (f64::from(before[axis]) - f64::from(after[axis])).abs();
            self.max_abs_delta = self.max_abs_delta.max(abs_delta);
            if before[axis].to_bits() != after[axis].to_bits() {
                self.bit_exact = false;
                self.differences.push(PositionDifference {
                    location: location.into(),
                    axis,
                    source_value: before[axis],
                    localized_value: after[axis],
                    source_bits: format!("0x{:08x}", before[axis].to_bits()),
                    localized_bits: format!("0x{:08x}", after[axis].to_bits()),
                    abs_delta,
                });
            }
        }
    }

    fn camera(&mut self, label: &str, before: CanvasSceneCamera, after: CanvasSceneCamera) {
        self.position(
            &format!("{label}.position"),
            before.position,
            after.position,
        );
        if let (Some(before), Some(after)) = (before.target, after.target) {
            self.position(&format!("{label}.target"), before, after);
        }
    }
}

fn placed(frame: CanvasWorldFrame, point: [f32; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| frame.origin()[axis] + f64::from(point[axis]))
}
fn placed_camera(frame: CanvasWorldFrame, camera: CanvasSceneCamera) -> CanvasSceneCamera<f64> {
    camera.with_coordinates(
        placed(frame, camera.position),
        camera.target.map(|point| placed(frame, point)),
    )
}

#[cfg(test)]
#[path = "world_scene/tests.rs"]
mod tests;
