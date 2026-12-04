//! 浏览器宿主只有 Canvas/Promise 适配；实际使用同一个生产渲染器。
#[cfg(target_arch = "wasm32")]
#[path = "web_scene/browser.rs"]
mod browser;
#[cfg(target_arch = "wasm32")]
#[path = "minimal_scene/host.rs"]
mod host;
#[cfg(target_arch = "wasm32")]
#[path = "minimal_scene/scene.rs"]
mod scene;
#[cfg(target_arch = "wasm32")]
pub use browser::{create_scene, BrowserScene};
