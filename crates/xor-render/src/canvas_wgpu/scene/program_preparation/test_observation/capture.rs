//! 真实最终Native出口借用捕获；不借portable emission重新构造输入。
use super::*;
use xor_xsl::{
    native_wgsl::{NativeWgslProgram, SurfaceHostBindings, SurfaceHostLimits},
    shader_module::ShaderModuleTarget,
};
pub(in crate::canvas_wgpu::scene) fn begin_native(
    group: Option<u64>,
    author: &NativeWgslProgram,
    host: &str,
    bindings: &SurfaceHostBindings,
    target: ShaderModuleTarget,
) -> Option<Span> {
    let mut span = begin_api("link", group, || {
        let limits = SurfaceHostLimits::default();
        json!({"program_digest":author.digest(),"compiler_fingerprint":xor_xsl::shader_module::compiler_fingerprint(),"native_abi":xor_xsl::native_wgsl::ABI_VERSION,
            "target_naga29_bits":target.naga29_bits(),"naga_version":xor_xsl::shader_module::NAGA_VERSION,
            "author_ir_items":author.reflection().ir_items,
            "limits":{"max_source_bytes":limits.max_source_bytes,"max_ir_items":limits.max_ir_items,
                "max_entry_points":limits.max_entry_points,"max_resources":limits.max_resources}})
    })?;
    if span.trace.captures.fetch_add(1, Ordering::Relaxed) >= 128 {
        span.trace.fail("Native Host捕获超128份");
        return None;
    }
    span.artifact("author.wgsl", author.author_source().as_bytes());
    span.artifact("host.wgsl", host.as_bytes());
    let parameters = json!({"material_bridge":bindings.material_bridge,
        "textures":bindings.textures.iter().map(|v|json!({"slot":v.slot.ordinal(),
            "operation":format!("{:?}",v.operation),"name":v.name})).collect::<Vec<_>>(),
        "parameters":bindings.parameters.iter().map(|v|json!({"parameter_name":v.parameter_name,
            "slot":v.slot,"value_type":v.value_type.wgsl_type_name(),"name":v.name})).collect::<Vec<_>>()});
    for (suffix, result) in [
        (
            "interface.json",
            serde_json::to_vec(author.parameter_interface()),
        ),
        ("bindings.json", serde_json::to_vec(&parameters)),
    ] {
        match result {
            Ok(bytes) => span.artifact(suffix, &bytes),
            Err(error) => span.trace.fail(error),
        }
    }
    span.restart();
    Some(span)
}
