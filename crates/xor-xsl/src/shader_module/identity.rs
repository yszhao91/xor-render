//! 通用模块只有一个语义摘要；限额不参与身份，也不创建编译或PSO缓存。
use sha2::{Digest, Sha256};

/// 通用Module编译器身份唯一来源；资产/Cook不能各自维护Rust源码feed清单。
pub fn compiler_fingerprint() -> [u8; 32] {
    compiler_hash().finalize().into()
}

fn compiler_hash() -> Sha256 {
    let mut hash = Sha256::new();
    hash.update(b"xor-shader-module-wgsl-naga29.0.1-oil0.22.0-link-4\0");
    hash.update(b"naga29-backport/103a70e581e2ed14ea1fb4edbe377fd8acba7b52/xor-stage-2\0");
    // 单一受控 Naga 的真实语义源码与官方基线身份；不拿 vanilla29 名称冒相同编译器。
    // DerivedModule 与 Redirector 是同一实际链接 Owner；同时绑定官方原件清单及真实实现。
    for implementation in [
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga_oil/UPSTREAM.json"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga_oil/src/redirect.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga_oil/src/derive.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/UPSTREAM.json"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/valid/expression.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/mod.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/front/wgsl/lower/mod.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/front/wgsl/parse/number.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/pipeline_constants.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/normalized.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/hlsl/mod.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/hlsl/writer.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/hlsl/help.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/hlsl/keywords.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/hlsl/ldexp.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/hlsl/normalized.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/spv/mod.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/spv/block.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/spv/normalized.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator/geometric.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator/reinterpret.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator/ldexp.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator/decomposition.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator/packing.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator/packing/half.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator/packing/integer.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/constant_evaluator/packing/normalized.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/front/wgsl/lower/bitcast.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/ir/mod.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/proc/overloads/mathfunction.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/hlsl/bitcast.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/common/wgsl/to_wgsl.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/wgsl/writer.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/glsl/writer.rs"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/naga/src/back/msl/writer.rs"
        )),
        include_str!("identity.rs"),
        include_str!("link.rs"),
        include_str!("link/types.rs"),
        include_str!("link/source.rs"),
        include_str!("link/admission.rs"),
        include_str!("link/assembly.rs"),
        include_str!("link/extraction.rs"),
        include_str!("link/names.rs"),
        include_str!("library.rs"),
        include_str!("library/admission.rs"),
        include_str!("library/consume.rs"),
        include_str!("library/scope.rs"),
        include_str!("compile.rs"),
        include_str!("diagnostic.rs"),
        include_str!("limits.rs"),
        include_str!("constant_value.rs"),
        include_str!("type_projection.rs"),
        include_str!("layout.rs"),
        include_str!("layout/arithmetic.rs"),
        include_str!("layout/attributes.rs"),
        include_str!("layout/budget.rs"),
        include_str!("layout/capture.rs"),
        include_str!("layout/errors.rs"),
        include_str!("layout/equivalence.rs"),
        include_str!("layout/logical.rs"),
        include_str!("layout/normalize.rs"),
        include_str!("layout/structs.rs"),
        include_str!("layout/symbols.rs"),
        include_str!("layout/tokens.rs"),
        include_str!("specialization.rs"),
        include_str!("specialization/types.rs"),
        include_str!("specialization/normalize.rs"),
        include_str!("specialization/pipeline.rs"),
        include_str!("specialization/emission.rs"),
        include_str!("specialization/layout_equivalence.rs"),
        include_str!("specialization/resolved.rs"),
        include_str!("specialization/stage.rs"),
        include_str!("specialization/effective.rs"),
        include_str!("naga_core.rs"),
        include_str!("ir.rs"),
        include_str!("control_flow.rs"),
        include_str!("target.rs"),
        include_str!("types.rs"),
        include_str!("types/resources.rs"),
        include_str!("reflection.rs"),
        include_str!("reflection/atomic.rs"),
        include_str!("uniformity.rs"),
        include_str!("uniformity/calls.rs"),
        include_str!("uniformity/checker.rs"),
        include_str!("uniformity/control.rs"),
        include_str!("uniformity/diagnostics.rs"),
        include_str!("uniformity/expressions.rs"),
        include_str!("uniformity/loops.rs"),
        include_str!("uniformity/module.rs"),
        include_str!("uniformity/policy.rs"),
        include_str!("uniformity/side_effects.rs"),
        include_str!("uniformity/state.rs"),
        include_str!("uniformity/value.rs"),
        include_str!("reflection/resources.rs"),
        include_str!("reflection/entries.rs"),
        include_str!("reflection/sampling.rs"),
        include_str!("reflection/overrides.rs"),
    ] {
        hash.update((implementation.len() as u64).to_le_bytes());
        hash.update(implementation.as_bytes());
    }
    hash
}

pub(super) fn digest(source: &str, target: super::ShaderModuleTarget) -> [u8; 32] {
    let mut hash = compiler_hash();
    hash.update(target.naga29_bits().to_le_bytes());
    hash.update((source.len() as u64).to_le_bytes());
    hash.update(source.as_bytes());
    hash.finalize().into()
}

pub(super) fn library_digest(
    source: &str,
    exports: impl Iterator<Item = impl AsRef<str>>,
) -> [u8; 32] {
    let mut hash = compiler_hash();
    hash.update(b"xor-shader-library-explicit-exports-1\0");
    hash.update((source.len() as u64).to_le_bytes());
    hash.update(source.as_bytes());
    for export in exports {
        let export = export.as_ref();
        hash.update((export.len() as u64).to_le_bytes());
        hash.update(export.as_bytes());
    }
    hash.finalize().into()
}

/// 单一阶段身份只依作者程序、选中入口和Naga有效typed常量，不依赖后端导出文本。
pub(super) fn specialized_digest(base: [u8; 32], entry: &str, effective: &[u8]) -> [u8; 32] {
    let mut hash = compiler_hash();
    hash.update(b"xor-shader-module-specialized-stage-2\0");
    hash.update(base);
    hash.update((entry.len() as u64).to_le_bytes());
    hash.update(entry.as_bytes());
    hash.update((effective.len() as u64).to_le_bytes());
    hash.update(effective);
    hash.finalize().into()
}
