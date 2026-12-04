//! 仅提交表示适配：两路消费同一个已验证Stage，不复制特化算法。
use super::super::ComputeError as Error;
use std::borrow::Cow;
use xor_xsl::shader_module::SpecializedShaderStage;

pub(in crate::canvas_wgpu::compute) fn from_stage(
    stage: SpecializedShaderStage,
) -> Result<wgpu::ShaderSource<'static>, Error> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // 所有Native后端沿同一安全API/真实caps；DX12/Vulkan已纳验收，其它仍未测。
        // Cow static要求一次临时clone；保Core quota和原计时，堆峰值/精确bytes未测。
        Ok(wgpu::ShaderSource::Naga(Cow::Owned(
            stage.naga29_module().clone(),
        )))
    }
    #[cfg(target_arch = "wasm32")]
    {
        portable(stage)
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn portable(stage: SpecializedShaderStage) -> Result<wgpu::ShaderSource<'static>, Error> {
    let portable = stage
        .into_wgsl()
        .map_err(|e| Error::Unsupported(format!("Web路径需要WGSL，公共Stage导出失败：{e}")))?;
    // WGSL适配本身经共同导出/parse/validate；显式拥有文本，不泄漏短期borrow。
    Ok(wgpu::ShaderSource::Wgsl(Cow::Owned(
        portable.source().to_owned(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_portable_compute_remains_valid() {
        let original=xor_xsl::shader_module::compile_shader_module("@group(0) @binding(0) var<storage,read_write> values:array<u32>; @compute @workgroup_size(1) fn main(){values[0]=17u;}","portable-host.wgsl",&Default::default()).unwrap();
        let stage = xor_xsl::shader_module::specialize_shader_stage(
            &original,
            "main",
            &[],
            Default::default(),
        )
        .unwrap();
        let source = portable(stage).unwrap();
        let wgpu::ShaderSource::Wgsl(Cow::Owned(text)) = source else {
            panic!("portable必须保持普通WGSL合同")
        };
        let compiled = xor_xsl::shader_module::compile_shader_module(
            &text,
            "portable-roundtrip.wgsl",
            &Default::default(),
        )
        .unwrap();
        assert_eq!(compiled.reflection().entries[0].name, "main");
        assert_eq!(compiled.reflection().resources.len(), 1);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn padded_storage_keeps_native_when_portable_cannot_preserve_layout() {
        use xor_xsl::shader_module::{compile_shader_module, specialize_shader_stage};
        let author = r#"
struct P { @size(16) a:f32,b:f32 }
@group(0) @binding(0) var<storage,read> input_values:P;
@group(0) @binding(1) var<storage,read_write> output_values:array<f32>;
@compute @workgroup_size(1) fn main(){output_values[0]=input_values.b;}
"#;
        let original =
            compile_shader_module(author, "padded-host.wgsl", &Default::default()).unwrap();
        let stage = || specialize_shader_stage(&original, "main", &[], Default::default()).unwrap();
        let wgpu::ShaderSource::Naga(module) = from_stage(stage()).unwrap() else {
            panic!("Native不得因portable表达能力不足被禁用");
        };
        let global = module
            .global_variables
            .iter()
            .find(|(_, global)| {
                global
                    .binding
                    .as_ref()
                    .is_some_and(|binding| binding.group == 0 && binding.binding == 0)
            })
            .unwrap()
            .1;
        let wgpu::naga::TypeInner::Struct { members, span } = &module.types[global.ty].inner else {
            panic!("原@size结构必须仍是Native IR资源");
        };
        assert_eq!(*span, 20);
        assert_eq!(members[1].offset, 16);
        // 独立从同一作者源特化；导出改变布局时只能拒portable，不退化Native IR。
        assert!(matches!(portable(stage()), Err(Error::Unsupported(_))));
    }
}
