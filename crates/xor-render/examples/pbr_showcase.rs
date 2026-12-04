//! 使用公共生产入口观察真实外部PBR模型；此处只负责装配和结果出口。
#[path = "pbr_showcase/app.rs"]
mod app;
#[path = "pbr_showcase/arguments.rs"]
mod arguments;
#[path = "pbr_showcase/assets.rs"]
mod assets;
#[path = "pbr_showcase/capture.rs"]
mod capture;
#[path = "pbr_showcase/device.rs"]
mod device;
#[path = "pbr_showcase/environment.rs"]
mod environment;
#[path = "pbr_showcase/runner.rs"]
mod runner;
#[path = "pbr_showcase/scene.rs"]
mod scene;
#[path = "pbr_showcase/validation.rs"]
mod validation;
#[path = "pbr_showcase/world_reference.rs"]
mod world_reference;
#[path = "pbr_showcase/world_scene.rs"]
mod world_scene;

fn main() {
    match arguments::parse(std::env::args().skip(1)).and_then(app::run) {
        Ok(report) => {
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
            // app已保存完整候选/参考/report；严格不等返回失败退出码，不伪装验证成功。
            if report["status"] == "failed_same_source_reference" {
                std::process::exit(1);
            }
        }
        Err(error) => {
            eprintln!("{}", serde_json::json!({"status":"failed","error":error}));
            std::process::exit(1);
        }
    }
}
