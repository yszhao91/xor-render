//! 同网页九灯的原生持续性能入口；不修改生产Renderer或另写照明算法。
#[path = "native_scene_benchmark/arguments.rs"]
mod arguments;
#[path = "native_scene_benchmark/device.rs"]
mod device;
#[path = "shared/frame_statistics.rs"]
mod frame_statistics;
#[path = "production_baseline/gpu_span.rs"]
mod gpu_span;
#[path = "web_scene/lighting.rs"]
mod lighting;
#[path = "native_scene_benchmark/output.rs"]
mod output;
#[path = "web_scene/quality.rs"]
mod quality;
#[path = "native_scene_benchmark/report.rs"]
mod report;
#[path = "native_scene_benchmark/sampling.rs"]
mod sampling;
#[path = "minimal_scene/scene.rs"]
mod scene;

fn main() -> Result<(), String> {
    let args = arguments::parse(std::env::args().skip(1))?;
    if cfg!(debug_assertions) {
        return Err("性能入口须使用--release；不把调试构建当原生性能".into());
    }
    std::fs::create_dir_all(&args.output).map_err(|e| e.to_string())?;
    let context = device::acquire(&args)?;
    let errors = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let capture = errors.clone();
    context
        .device()
        .on_uncaptured_error(std::sync::Arc::new(move |error: wgpu::Error| {
            eprintln!("未捕获GPU错误：{error}");
            capture.lock().unwrap().push(error.to_string());
        }));
    let result = sampling::run(&context, &args, &errors)?;
    if !errors.lock().unwrap().is_empty() {
        return Err(format!("GPU存在非预期错误：{:?}", errors.lock().unwrap()));
    }
    let path = args.output.join("report.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&result).unwrap())
        .map_err(|e| e.to_string())?;
    println!("原生九灯报告：{}", path.display());
    Ok(())
}
