//! Cargo只核对/复制已经准备的本地DXC组件，不联网、不读SDK/PATH，不启用Device能力。
#[cfg(feature = "bundled-dxc")]
#[path = "build_support/dxc.rs"]
mod dxc;
#[cfg(feature = "bundled-dxc")]
#[path = "build_support/dxc_component.rs"]
mod dxc_component;
#[cfg(feature = "bundled-dxc")]
use std::{env, path::PathBuf};

fn main() {
    #[cfg(feature = "bundled-dxc")]
    deploy_bundled_dxc();
}

#[cfg(feature = "bundled-dxc")]
fn deploy_bundled_dxc() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_support/dxc.rs");
    println!("cargo:rerun-if-changed=build_support/dxc_component.rs");
    println!("cargo:rerun-if-changed=tools/dxc-pin.json");
    println!("cargo:rerun-if-env-changed=XOR_DXC_COMPONENT_ROOT");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let crate_root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let architecture = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let pin: serde_json::Value =
        serde_json::from_str(include_str!("tools/dxc-pin.json")).expect("固定DXC清单无效");
    // 未纳本片的架构保原baseline构建；需要f16时由公共descriptor入口准确拒缺依赖。
    if pin["architectures"].get(&architecture).is_none() {
        return;
    }
    let component = env::var_os("XOR_DXC_COMPONENT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate_root.join(".tools/native/dxc"))
        .join(&architecture);
    println!("cargo:rerun-if-changed={}", component.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let profile = out
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .filter(|_| {
            out.parent()
                .and_then(|p| p.parent())
                .and_then(|p| p.file_name())
                .is_some_and(|p| p == "build")
        })
        .expect("OUT_DIR不是Cargo原profile/build/<package>/out布局");
    dxc::deploy(&component, &profile.join("native/dxc"), &pin, &architecture)
        .unwrap_or_else(|e| panic!("DXC本地组件准备/部署失败：{e}；先运行xor-gpu包内tools/prepare_dxc.py，使用--component-root显式目录并设置XOR_DXC_COMPONENT_ROOT；Cargo不会联网"));
}
