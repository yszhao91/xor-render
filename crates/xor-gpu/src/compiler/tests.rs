//! 只核descriptor资格/路径，不用假DLL冒实际加载、Adapter或Device能力通过。
use super::*;
use std::{fs, path::Path};

fn descriptor(compiler: wgpu::Dx12Compiler) -> wgpu::InstanceDescriptor {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::DX12;
    descriptor.backend_options.dx12.shader_compiler = compiler;
    descriptor
}
fn component(root: &Path) {
    let directory = root.join("native/dxc");
    fs::create_dir_all(&directory).unwrap();
    for name in ["dxcompiler.dll", "dxil.dll", "component.json"] {
        fs::write(directory.join(name), b"descriptor-only fixture").unwrap();
    }
    fs::write(root.join("dxil.dll"), b"descriptor-only fixture").unwrap();
    fs::create_dir_all(root.join("deps")).unwrap();
    fs::write(root.join("deps/dxil.dll"), b"descriptor-only fixture").unwrap();
}
fn path(descriptor: wgpu::InstanceDescriptor) -> std::path::PathBuf {
    match descriptor.backend_options.dx12.shader_compiler {
        wgpu::Dx12Compiler::DynamicDxc { dxc_path } => dxc_path.into(),
        _ => panic!("应选择实际随程序的DynamicDxc路径"),
    }
}

#[test]
fn only_required_half_on_dx12_with_auto_needs_bundled_compiler() {
    let half = wgpu::Features::SHADER_F16;
    let auto = descriptor(wgpu::Dx12Compiler::Auto);
    assert!(needs_bundled_dxc(&auto, half));
    assert!(!needs_bundled_dxc(&auto, wgpu::Features::empty()));
    let mut vulkan = descriptor(wgpu::Dx12Compiler::Auto);
    vulkan.backends = wgpu::Backends::VULKAN;
    assert!(!needs_bundled_dxc(&vulkan, half));
    for compiler in [
        wgpu::Dx12Compiler::Fxc,
        wgpu::Dx12Compiler::default_dynamic_dxc(),
    ] {
        assert!(!needs_bundled_dxc(&descriptor(compiler), half));
    }
}

#[test]
fn executable_and_exact_cargo_test_layout_borrow_same_component() {
    let directory = tempfile::tempdir().unwrap();
    component(directory.path());
    let expected = directory
        .path()
        .join("native/dxc/dxcompiler.dll")
        .canonicalize()
        .unwrap();
    for relative in ["xor.exe", "deps/xor_gpu-0123456789abcdef.exe"] {
        let actual = path(
            for_executable(
                descriptor(wgpu::Dx12Compiler::Auto),
                &directory.path().join(relative),
            )
            .unwrap(),
        );
        assert_eq!(actual, expected);
        assert!(actual.is_absolute());
    }
}

#[test]
fn no_search_of_sdk_path_or_arbitrary_ancestors_and_missing_pair_is_rejected() {
    let directory = tempfile::tempdir().unwrap();
    component(directory.path());
    for relative in [
        "child/xor.exe",
        "deps/arbitrary.exe",
        "deps/xor_gpu-not-a-cargo-hash.exe",
    ] {
        assert!(matches!(
            for_executable(
                descriptor(wgpu::Dx12Compiler::Auto),
                &directory.path().join(relative)
            ),
            Err(GpuContextError::ShaderCompiler(_))
        ));
    }
    fs::remove_file(directory.path().join("native/dxc/dxil.dll")).unwrap();
    let error = for_executable(
        descriptor(wgpu::Dx12Compiler::Auto),
        &directory.path().join("xor.exe"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("dxil.dll"));
}
