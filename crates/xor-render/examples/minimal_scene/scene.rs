//! 公开示例的唯一程序场景，不读取作者项目或第三方资源。局部长度单位为米。
use xor_render::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{
        CanvasLayerMask, CanvasLightKind, CanvasProjection, CanvasSceneCamera, CanvasSceneLight,
        CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
    },
};

#[cfg(test)]
#[path = "../web_scene/controls_tests.rs"]
mod controls_tests;

pub(super) fn scene() -> CanvasSceneSnapshot {
    let mut cube = CanvasSceneObject::new("generated-cube", CanvasSceneShape::Cube);
    cube.position = [-0.8, 0.6, 0.0];
    cube.scale = [0.6; 3];
    cube.material.inline_surface.base_color = [0.12, 0.38, 0.8, 1.0];
    cube.material.inline_surface.metallic = 0.7;
    cube.material.inline_surface.roughness = 0.25;
    let mut sphere = CanvasSceneObject::new("generated-sphere", CanvasSceneShape::Sphere);
    sphere.position = [0.85, 0.6, 0.0];
    sphere.scale = [0.6; 3];
    sphere.material.inline_surface.base_color = [0.75, 0.24, 0.08, 1.0];
    sphere.material.inline_surface.roughness = 0.65;
    let mut floor = CanvasSceneObject::new("generated-floor", CanvasSceneShape::Plane);
    floor.scale = [5.0, 1.0, 5.0];
    floor.material.inline_surface.base_color = [0.16, 0.18, 0.2, 1.0];
    floor.material.inline_surface.roughness = 0.9;
    let mut light = CanvasSceneLight::new("generated-sun", CanvasLightKind::Directional);
    light.direction = [-0.45, -0.75, -0.48];
    light.intensity = 1500.0;
    CanvasSceneSnapshot {
        objects: vec![cube, sphere, floor],
        lights: vec![light],
        ..Default::default()
    }
}

pub(super) fn request(width: u32, height: u32) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "public-demo".into(),
        rect: PhysicalCanvasRect::new(0, 0, width, height),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.03, 0.04, 0.06, 1.0],
        view_camera: Some(RenderViewCamera {
            camera: CanvasSceneCamera {
                cull_mask: CanvasLayerMask::ALL,
                position: [4.0, 3.0, 6.0],
                target: Some([0.0, 0.5, 0.0]),
                up: Some([0.0, 1.0, 0.0]),
                rotation_degrees: [0.0; 3],
                projection: CanvasProjection::Perspective {
                    vertical_fov_degrees: 45.0,
                    near: 0.05,
                    far: 100.0,
                },
            },
            cut_revision: 1,
            visibility_distance: Default::default(),
        }),
        auxiliary_outputs: Default::default(),
    }
}

/// Web 演示的有限配置。相机绕 [0, 0.5, 0] 米旋转，角度为度；太阳照度为 lx。
/// 字段只可通过 checked 构造，非法输入不改变上一帧的配置。
#[cfg(any(target_arch = "wasm32", test))]
#[derive(Debug, Clone, Copy)]
pub(super) struct SceneConfig {
    values: [f32; 10],
    pub style: xor_render::canvas_scene::CanvasDisplayStyle,
}

#[cfg(any(target_arch = "wasm32", test))]
impl SceneConfig {
    /// 顺序：相机 yaw/pitch/distance，立方体 roughness/metallic，球 roughness/metallic，
    /// 太阳 lux/azimuth/elevation。方位角 0 指向 +Z，90 指向 +X；高程角朝 +Y。
    pub fn checked(values: &[f32], style: &str) -> Result<Self, String> {
        use xor_render::canvas_scene::CanvasDisplayStyle;
        let values: [f32; 10] = values
            .try_into()
            .map_err(|_| "configure 要求恰好 10 个数值".to_string())?;
        let bounds = [
            (-180.0, 180.0, "相机方位角（度）"),
            (5.0, 85.0, "相机俯仰角（度）"),
            (3.0, 20.0, "相机距离（米）"),
            (0.0, 1.0, "立方体粗糙度"),
            (0.0, 1.0, "立方体金属度"),
            (0.0, 1.0, "球体粗糙度"),
            (0.0, 1.0, "球体金属度"),
            (0.0, 120_000.0, "太阳照度（lx）"),
            (-180.0, 180.0, "太阳方位角（度）"),
            (5.0, 90.0, "太阳高度角（度）"),
        ];
        for (value, (min, max, name)) in values.iter().zip(bounds) {
            if !value.is_finite() || !(min..=max).contains(value) {
                return Err(format!("{name} 必须为 {min}..={max} 内的有限值"));
            }
        }
        let style = match style {
            "shaded" => CanvasDisplayStyle::Shaded,
            "wireframe" => CanvasDisplayStyle::Wireframe,
            "shaded-edges" => CanvasDisplayStyle::ShadedEdges,
            _ => return Err("显示样式必须为 shaded / wireframe / shaded-edges".into()),
        };
        Ok(Self { values, style })
    }

    /// 仅修改原程序场景的作者参数；仍由同一个渲染器管理材质、几何与灯光资源。
    pub fn scene(self) -> CanvasSceneSnapshot {
        let mut scene = scene();
        scene.objects[0].material.inline_surface.roughness = self.values[3];
        scene.objects[0].material.inline_surface.metallic = self.values[4];
        scene.objects[1].material.inline_surface.roughness = self.values[5];
        scene.objects[1].material.inline_surface.metallic = self.values[6];
        scene.lights[0].intensity = self.values[7];
        let azimuth = self.values[8].to_radians();
        let elevation = self.values[9].to_radians();
        // 配置描述从原点看太阳的位置；灯光保存反向、指向场景的单位传播方向。
        scene.lights[0].direction = [
            -elevation.cos() * azimuth.sin(),
            -elevation.sin(),
            -elevation.cos() * azimuth.cos(),
        ];
        scene
    }

    pub fn request(self, width: u32, height: u32) -> RenderCanvasRequest {
        let mut request = request(width, height);
        // Game 必须隔离编辑器全局线框；仅网页主动选择的检查模式使用 Scene3D 合同。
        if self.style != xor_render::canvas_scene::CanvasDisplayStyle::Shaded {
            request.profile = RenderCanvasProfile::Scene3D;
        }
        let yaw = self.values[0].to_radians();
        let pitch = self.values[1].to_radians();
        let distance = self.values[2];
        if let Some(view) = request.view_camera.as_mut() {
            view.camera.position = [
                distance * pitch.cos() * yaw.sin(),
                0.5 + distance * pitch.sin(),
                distance * pitch.cos() * yaw.cos(),
            ];
        }
        request
    }
}
