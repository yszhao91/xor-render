//! 开发验收入口；运行同一个生产 Canvas 执行器，输出版本化 JSON。

#[path = "production_baseline/arguments.rs"]
mod arguments;
#[path = "production_baseline/environment.rs"]
mod environment;
#[path = "production_baseline/fixtures.rs"]
mod fixtures;
#[path = "production_baseline/gpu_span.rs"]
mod gpu_span;
#[path = "production_baseline/light_stages.rs"]
mod light_stages;
#[path = "production_baseline/output.rs"]
mod output;
#[path = "production_baseline/runner.rs"]
mod runner;

fn main() {
    let result = arguments::parse(std::env::args().skip(1)).and_then(|args| {
        if args.dry_run {
            return Ok(serde_json::json!({"schema_version":1,"dry_run":true,"config":args}));
        }
        runner::run(args)
    });
    match result {
        Ok(report) => println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("报告必须可序列化")
        ),
        Err(error) => {
            println!(
                "{}",
                serde_json::json!({"schema_version":1,"status":"failed","error":error})
            );
            std::process::exit(1);
        }
    }
}
