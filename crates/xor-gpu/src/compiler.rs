//! 按已请求能力选择随程序发行的DXC；不探测SDK/PATH、不改变普通入口的编译器。
use crate::GpuContextError;

/// 为声明的能力补齐实例编译器描述符；实际支持仍由原Adapter/Device核验。
/// 只在Windows的DX12+SHADER_F16且原选择Auto时使用随程序部署的绝对DLL路径。
/// 其余显式compiler策略、非Windows及未请求f16的路径原样保留。
pub fn shader_instance_descriptor(
    descriptor: wgpu::InstanceDescriptor,
    required: wgpu::Features,
) -> Result<wgpu::InstanceDescriptor, GpuContextError> {
    #[cfg(windows)]
    if needs_bundled_dxc(&descriptor, required) {
        let executable = std::env::current_exe()
            .map_err(|e| GpuContextError::ShaderCompiler(format!("定位当前程序失败：{e}")))?;
        return for_executable(descriptor, &executable);
    }
    let _ = required;
    Ok(descriptor)
}

#[cfg(any(windows, test))]
fn needs_bundled_dxc(descriptor: &wgpu::InstanceDescriptor, required: wgpu::Features) -> bool {
    required.contains(wgpu::Features::SHADER_F16)
        && descriptor.backends.contains(wgpu::Backends::DX12)
        && matches!(
            descriptor.backend_options.dx12.shader_compiler,
            wgpu::Dx12Compiler::Auto
        )
}

#[cfg(any(windows, test))]
fn for_executable(
    mut descriptor: wgpu::InstanceDescriptor,
    executable: &std::path::Path,
) -> Result<wgpu::InstanceDescriptor, GpuContextError> {
    let invalid = |message| GpuContextError::ShaderCompiler(message);
    let mut root = executable
        .parent()
        .ok_or_else(|| invalid("当前程序没有父目录".into()))?;
    // Cargo test二进制只能按确切deps/<name>-<16hex>.exe布局借父级组件，不扫描祖先目录。
    let cargo_test = executable
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.rsplit_once('-'))
        .is_some_and(|(_, hash)| hash.len() == 16 && hash.bytes().all(|c| c.is_ascii_hexdigit()));
    if root.file_name().is_some_and(|name| name == "deps") && cargo_test {
        root = root
            .parent()
            .ok_or_else(|| invalid("Cargo deps没有父目录".into()))?;
    }
    let component = root.join("native/dxc");
    let validator = executable.parent().unwrap().join("dxil.dll");
    if !validator.is_file() {
        return Err(invalid(format!(
            "SHADER_F16需要随程序部署的validator，缺少{}",
            validator.display()
        )));
    }
    for name in ["dxcompiler.dll", "dxil.dll", "component.json"] {
        if !component.join(name).is_file() {
            return Err(invalid(format!(
                "SHADER_F16需要已部署的官方DXC组件，缺少{}；请使用tools/gpu/prepare_dxc.py准备并随程序部署",
                component.join(name).display()
            )));
        }
    }
    let compiler = component
        .join("dxcompiler.dll")
        .canonicalize()
        .map_err(|e| invalid(format!("解析已部署DXC路径失败：{e}")))?;
    let compiler = compiler
        .to_str()
        .ok_or_else(|| invalid("已部署DXC路径不是UTF-8".into()))?;
    descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::DynamicDxc {
        dxc_path: compiler.into(),
    };
    Ok(descriptor)
}

#[cfg(test)]
mod tests;
