//! 加载与运行的轻量宿主；模型和环境都沿现有公开生产合同。
use super::{arguments::Arguments, assets, environment, runner, scene};
use serde_json::{json, Value};
use xor_render::production::{
    BloomConfig, ProductionRendererConfig, SceneMsaaMode, ShadowQuality, SpecularAaMode,
    TemporalAaMode,
};

pub(super) fn run(args: Arguments) -> Result<Value, String> {
    let model = assets::load(&args.model, args.normal_statistics, args.dynamic)?;
    let mut scene_snapshot = scene::prepare(&model);
    let model_report = model.report;
    let mut assets = model.assets;
    let environment_report = environment::apply(&args, &mut scene_snapshot, &mut assets)?;
    let views = args
        .yaws
        .iter()
        .enumerate()
        .map(|(index, yaw)| runner::ShowcaseView {
            label: format!("view-{index:02}-yaw-{yaw:.0}"),
            camera: scene::camera(*yaw, args.distance),
        })
        .collect();
    let config = ProductionRendererConfig {
        specular_aa: if args.normal_footprint {
            SpecularAaMode::TextureFootprint
        } else if args.normal_statistics {
            SpecularAaMode::GeometricAndTexture
        } else if args.specular_aa {
            SpecularAaMode::Geometric
        } else {
            SpecularAaMode::Disabled
        },
        temporal_aa: if args.taa {
            TemporalAaMode::Taa
        } else {
            TemporalAaMode::Disabled
        },
        scene_msaa: if args.msaa {
            SceneMsaaMode::Msaa4x
        } else {
            SceneMsaaMode::Disabled
        },
        exposure_ev: args.exposure_ev,
        shadow_quality: ShadowQuality::High,
        default_directional_light_when_empty: false,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    std::fs::create_dir_all(&args.output).map_err(|e| e.to_string())?;
    let output = args.output.canonicalize().map_err(|e| e.to_string())?;
    let mut report = runner::run(runner::ShowcaseInput {
        scene: scene_snapshot,
        assets,
        config,
        extent: [args.width, args.height],
        backend: if args.backend == "vulkan" {
            wgpu::Backends::VULKAN
        } else {
            wgpu::Backends::DX12
        },
        output_dir: output.clone(),
        views,
        world_frame: args
            .world_origin
            .map(|origin| {
                xor_render::canvas_world::CanvasWorldFrame::new(
                    origin,
                    args.world_maximum_local_error,
                )
            })
            .transpose()
            .map_err(|error| error.to_string())?,
    })?;
    report["model"] = model_report;
    report["environment_source"] = environment_report;
    report["settings"] = json!({
        "extent": [args.width,args.height], "msaa": if args.msaa {4} else {1},
        "specular_aa":args.specular_aa || args.normal_statistics || args.normal_footprint, "specular_aa_mode":config.specular_aa.as_str(), "normal_statistics":args.normal_statistics, "specular_aa_screen_space_variance":config.specular_aa_settings.screen_space_variance,
        "specular_aa_threshold":config.specular_aa_settings.threshold,
        "normal_footprint":{"enabled":args.normal_footprint,"additional_normal_taps":16,"maximum_axis_footprint_texels":4,"domain":"原采样器/实际驻留normal/四倍更细子梯度；超域仅几何过滤","quality_and_cost":"尚须独立品质与真实成本证据，非完整积分"},
        "taa":args.taa, "image_frames_per_camera":if args.taa {8} else {1},
        "exposure_ev": args.exposure_ev, "tonemap": "ACES风格曲线；完整ACES色彩管理未完成", "bloom": false,
        "directional_shadow_resolution": 4096, "camera_distance": args.distance,
        "extra_directional_light": {"intensity":1500.0,"color":[1.0,0.97,0.93],"direction":[-0.45,-0.75,-0.48]},
        "post_processing": "仅Xor生产色调映射和sRGB输出；PNG编码不做后期修图",
        "acceptance_scope": "单个真实外部模型的画质观察；不是专业引擎/大场景/FPS验收"
    });
    std::fs::write(
        output.join("report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    Ok(report)
}
