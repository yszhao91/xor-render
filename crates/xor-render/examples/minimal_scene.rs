//! 默认程序场景；可选HDR/XSL或已准备模型，复用Web宿主并实际GPU回读PPM。
#[cfg(not(target_arch = "wasm32"))]
#[path = "minimal_scene/host.rs"]
mod host;
#[cfg(not(target_arch = "wasm32"))]
#[path = "minimal_scene/native.rs"]
mod native;
#[cfg(not(target_arch = "wasm32"))]
#[path = "minimal_scene/scene.rs"]
mod scene;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let output = args.first().map(String::as_str).unwrap_or("xor-scene.ppm");
    let (studio, model, board) = match args.get(1).map(String::as_str) {
        None => (false, None, None),
        Some("--studio") if args.len() == 2 => (true, None, None),
        Some("--model") if args.len() == 3 => (true, Some(std::path::Path::new(&args[2])), None),
        Some("--board") if args.len() == 3 => (true, None, Some(args[2].as_str())),
        Some("--board") if args.len() == 4 => (
            true,
            Some(std::path::Path::new(&args[3])),
            Some(args[2].as_str()),
        ),
        _ => {
            return Err(
                "用法：minimal_scene <新输出.ppm> [--studio | --model <原Owner payload> | --board material-matrix/material-coat/material-transmission | --board material-normal <payload>]".into(),
            );
        }
    };
    pollster::block_on(native::run(
        std::path::Path::new(output),
        studio,
        model,
        board,
    ))
}

// 浏览器入口是 web_scene cdylib；这个原生文件输出例子不访问浏览器虚构文件系统。
#[cfg(target_arch = "wasm32")]
fn main() {}
