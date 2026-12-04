//! 点/聚光灯的位置、CSM未来root与视图必须处在同一局部域。
use super::*;

pub(super) fn scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = surface::fixture::scene_assets();
    scene.environment.mode = crate::canvas_scene::EnvironmentMode::Disabled;
    for object in &mut scene.objects {
        object.cast_shadows = true;
        object.material.inline_surface.emissive_strength = 0.0;
    }
    let mut sun = CanvasSceneLight::new("world-sun", CanvasLightKind::Directional);
    sun.direction = [0.0, 0.0, -1.0];
    sun.intensity = 2000.0;
    let mut point = CanvasSceneLight::new("world-point", CanvasLightKind::Point);
    point.position = [0.5, 0.25, 2.0];
    point.color = [1.0, 0.125, 0.25];
    point.intensity = 3000.0;
    let mut spot = CanvasSceneLight::new("world-spot", CanvasLightKind::Spot);
    spot.position = [-0.5, 0.25, 2.0];
    spot.direction = [0.0, 0.0, -1.0];
    spot.color = [0.125, 0.25, 1.0];
    spot.intensity = 3000.0;
    scene.lights = vec![sun, point, spot];
    (scene, assets)
}
pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_local_lights: true,
        shadow_quality: ShadowQuality::Low,
        directional_shadow_mode: DirectionalShadowMode::Cascades2,
        ..support::config(SceneMsaaMode::Msaa4x, 2)
    }
}

pub(super) fn reference(
    context: &Arc<xor_gpu::GpuContext>,
    assets: &RenderAssetSnapshot,
    source: &CanvasWorldSceneSnapshot,
    frame: CanvasWorldFrame,
    views: &[RenderCanvasRequest<f64>],
    label: &str,
) -> support::Capture {
    let local = frame.localize(source).unwrap();
    let mut renderer = support::renderer(context, assets, config());
    renderer.set_scene(&local);
    let local_views = frame.localize_requests(views).unwrap();
    let capture = support::submit(
        support::encode_local(&mut renderer, context, &local_views),
        context,
        label,
    );
    evidence::facts(&format!("{label}-facts"), &renderer, &capture);
    capture
}

pub(super) struct Ledgers(
    Vec<(
        &'static str,
        crate::canvas_wgpu::resource_budget::ResourceBudget,
    )>,
);
impl Ledgers {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let scene = &renderer.scene;
        Self(vec![
            ("geometry", scene.geometry_pages.budget().clone()),
            ("textures", scene.resident_texture_budget.clone()),
            (
                "object_material_sampling",
                scene.instance_buffers.resource_budget().clone(),
            ),
            ("visibility_caster_count", scene.visibility_budget.clone()),
            ("lod", scene.lod_budget.clone()),
            ("target_uniform_shadow", scene.target_budget.clone()),
            ("local_lighting", scene.local_lighting.budget.clone()),
            ("m1", scene.occlusion.test_budget()),
        ])
    }
    pub(super) fn used(&self) -> Vec<u64> {
        self.0
            .iter()
            .map(|(_, budget)| budget.used_bytes())
            .collect()
    }
    pub(super) fn held(&self) {
        assert!(self.0[5].1.used_bytes() > 0);
    }
    pub(super) fn zero(&self) {
        evidence::json(
            "e66-final-ledgers",
            serde_json::json!({
            "actual_ledgers":self.0.iter().map(|(name,budget)|serde_json::json!({
                "name":name,"used":budget.used_bytes()})).collect::<Vec<_>>() }),
        );
        assert!(
            self.used().into_iter().all(|used| used == 0),
            "全部owner/命令释放后八账本归零"
        );
    }
}
