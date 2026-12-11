//! 同平台比较入口：导出原示例的同源数据，或运行真实原生Surface窗口。
#[path = "render_comparison/arguments.rs"]
mod arguments;
#[path = "render_comparison/export.rs"]
mod export;
#[path = "render_comparison/fixture.rs"]
mod fixture;
#[path = "shared/frame_statistics.rs"]
mod frame_statistics;
#[path = "web_scene/instances.rs"]
mod instances;
#[path = "web_scene/lighting.rs"]
mod lighting;
#[path = "web_scene/material_board.rs"]
mod material_board;
#[path = "render_comparison/presentation.rs"]
mod presentation;
#[path = "render_comparison/report.rs"]
mod report;
#[path = "minimal_scene/scene.rs"]
mod scene;
#[path = "render_comparison/window.rs"]
mod window;

#[cfg(test)]
#[path = "render_comparison/contracts.rs"]
mod contracts;

fn main() -> Result<(), String> {
    let args = arguments::parse(std::env::args().skip(1))?;
    let fixture = fixture::prepare(&args)?;
    match args.mode.as_str() {
        "export" => export::write(&fixture, &args),
        "window" if cfg!(debug_assertions) => Err("桌面性能入口必须使用Release".into()),
        "window" => window::run(fixture, args),
        _ => unreachable!("参数已校验"),
    }
}
