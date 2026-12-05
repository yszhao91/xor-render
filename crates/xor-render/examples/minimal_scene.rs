//! 原生最小生产场景：不读取外部资源，真实 GPU 回读为可查看的 PPM。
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
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "xor-scene.ppm".into());
    let mode = std::env::args().nth(2);
    if mode.as_deref().is_some_and(|value| value != "--studio") || std::env::args().len() > 3 {
        return Err("用法：minimal_scene <新输出.ppm> [--studio]".into());
    }
    pollster::block_on(native::run(std::path::Path::new(&output), mode.is_some()))
}

// 浏览器入口是 web_scene cdylib；这个原生文件输出例子不访问浏览器虚构文件系统。
#[cfg(target_arch = "wasm32")]
fn main() {}
