//! 只装配已有作者fixture及原资产Owner；中性导出不能另实现几何或材质。
use super::{arguments::Arguments, instances, lighting, material_board, scene::SceneConfig};
use xor_render::{
    canvas::RenderCanvasRequest,
    canvas_scene::{CanvasSceneSnapshot, EnvironmentMode},
    production::{ProductionRendererConfig, RenderAssetSnapshot, SceneMsaaMode, ShadowQuality},
};

pub(crate) struct Fixture {
    pub scene: CanvasSceneSnapshot,
    pub assets: RenderAssetSnapshot,
    pub request: RenderCanvasRequest,
    pub inputs: [f32; 10],
}
pub(crate) fn prepare(args: &Arguments) -> Result<Fixture, String> {
    let (distance, pitch) = match args.case.as_str() {
        "instances-64" => (18., 45.),
        "instances-1024" => (72., 55.),
        "material-matrix" => (14., 15.),
        "material-normal" => (9., 15.),
        _ => (3.2525573, 35.199993),
    };
    // 实例域47.5m见方：正向观察使72m距离覆盖全部角点，避免斜机位裁掉近角。
    let yaw = if args.case.starts_with("instances-") {
        0.
    } else {
        30.83332
    };
    let inputs = [yaw, pitch, distance, 0.25, 0.7, 0.65, 0., 1500., 45., 50.];
    let config = SceneConfig::checked(&inputs, "shaded")?;
    let mut scene = config.scene();
    let mut assets = RenderAssetSnapshot::default();
    let mut request = config.request(args.width, args.height);
    if let Some(side) = instances::side(&args.case) {
        instances::bind(side, &mut scene, &mut assets)?;
    } else if let Some(board) = material_board::Board::parse(&args.case) {
        let source = if args.case == "material-normal" {
            let path = args
                .payload
                .as_ref()
                .ok_or("法线案例要求原ToyCar payload")?;
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let model = xor_asset::importers::model_importer::decode_model_payload(
                &bytes,
                xor_asset::importers::model_importer::ModelImportLimits {
                    max_source_bytes: 64 << 20,
                    max_output_bytes: 64 << 20,
                    max_json_bytes: 4 << 20,
                    max_records: 8192,
                    max_working_bytes: 256 << 20,
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;
            Some(
                xor_render::production::model_bundle::assets_from_model("studio-model", 1, &model)
                    .map_err(|e| e.to_string())?,
            )
        } else {
            None
        };
        board.bind(false, &mut scene, &mut assets, source.as_ref())?;
        let view = request.view_camera.as_mut().ok_or("缺相机")?;
        let offset = board.center_y() - 0.5;
        view.camera.position[1] += offset;
        view.camera.target.as_mut().ok_or("缺相机目标")?[1] += offset;
    } else {
        lighting::Bench::parse(&args.case)
            .ok_or("未知原灯光案例")?
            .bind(&mut scene, lighting::LightingInput::default());
    }
    scene.environment.mode = EnvironmentMode::Disabled;
    xor_render::production::validate_render_scene_assets(&scene, &assets)
        .map_err(|e| e.to_string())?;
    Ok(Fixture {
        scene,
        assets,
        request,
        inputs,
    })
}
pub(crate) fn quality(case: &str) -> ProductionRendererConfig {
    let mut config = ProductionRendererConfig {
        scene_msaa: SceneMsaaMode::Msaa4x,
        shadow_quality: if case == "lighting-spot-shadow" {
            ShadowQuality::Low
        } else {
            ShadowQuality::Disabled
        },
        default_directional_light_when_empty: false,
        ..Default::default()
    };
    config.bloom.enabled = false;
    config
}
