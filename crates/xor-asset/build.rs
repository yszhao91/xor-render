//! 构建宿主显式提供本次依赖锁；不搜索源码祖先或猜测外部应用目录。
#[path = "build_support/dependency_lock.rs"]
mod dependency_lock;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_support/dependency_lock.rs");
    println!("cargo:rerun-if-env-changed=XOR_ASSET_DEPENDENCY_LOCK");
    let digest = std::env::var_os("XOR_ASSET_DEPENDENCY_LOCK").map(|configured| {
        let path = std::path::PathBuf::from(configured);
        // 仅 Cargo 的重建观察使用宿主路径，不将其写入代码、公开包或运行时状态。
        println!("cargo:rerun-if-changed={}", path.display());
        dependency_lock::read(&path, env!("CARGO_PKG_VERSION"))
            .unwrap_or_else(|reason| panic!("XOR_ASSET_DEPENDENCY_LOCK 配置错误：{reason}"))
    });
    let output =
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo 应提供 OUT_DIR"));
    std::fs::write(
        output.join("cook_dependency_lock.rs"),
        dependency_lock::declaration(digest),
    )
    .expect("无法写入 Cargo OUT_DIR 中的资产依赖身份");
}
