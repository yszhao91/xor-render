//! 原生编译语义和ABI来源的唯一身份Owner，程序摘要/Cook共同使用。
use sha2::{Digest, Sha256};

/// 包含语义版本、Naga锁定版本与唯一ABI原件；不声称实际设备已验证。
pub fn compiler_fingerprint() -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"xor-native-wgsl-naga29.0.1-native-ir-surface-host-link-11\0");
    hash.update(crate::shader_module::compiler_fingerprint());
    hash.update(b"naga_oil=0.22.0\0");
    hash.update(super::ABI_VERSION.as_bytes());
    hash.update(super::MASK_ABI_VERSION.as_bytes());
    hash.update(super::abi_source().as_bytes());
    hash.update(super::intrinsics::source().as_bytes());
    for source in [
        include_str!("../native_wgsl.rs"),
        include_str!("../material_program/types.rs"),
        include_str!("abi.rs"),
        include_str!("compiler.rs"),
        include_str!("mask.rs"),
        include_str!("validation.rs"),
        include_str!("types.rs"),
        include_str!("emission.rs"),
        include_str!("host.rs"),
        include_str!("host/types.rs"),
        include_str!("host/interface.rs"),
        include_str!("host/bindings.rs"),
        include_str!("host/prepare.rs"),
        include_str!("host/linking.rs"),
        include_str!("host/linking/portable.rs"),
        include_str!("abi/layout.rs"),
        include_str!("emission/layout.rs"),
        include_str!("../material_fields.rs"),
        include_str!("../material_fields/catalog.rs"),
        include_str!("../material_fields/types.rs"),
        include_str!("intrinsics.rs"),
        include_str!("intrinsics/operation.rs"),
        include_str!("intrinsics/signature.rs"),
        include_str!("intrinsics/emission.rs"),
        include_str!("uniformity/resources.rs"),
        include_str!("parameter_imports.rs"),
        include_str!("parameter_imports/emission.rs"),
        include_str!("../parameter_interface.rs"),
        include_str!("../parameter_interface/declaration.rs"),
        include_str!("../parameter_interface/directory.rs"),
        include_str!("../parameter_interface/bounded_entries.rs"),
        include_str!("../parameter_interface/name.rs"),
        include_str!("../parameter_interface/value.rs"),
        include_str!("../parameter_interface/value/bits.rs"),
        include_str!("../parameter_interface/value/codec.rs"),
        include_str!("../parameter_interface/value/literal.rs"),
        include_str!("../parameter_interface/identity.rs"),
    ] {
        hash.update(source.as_bytes());
    }
    hash.finalize().into()
}

/// 按已验证IR的真实可选根选产物ABI；不猜作者文本，不把无Mask旧产物升级。
pub fn artifact_abi_version(program: &super::NativeWgslProgram) -> &'static str {
    if program.mask().is_some() {
        super::MASK_ABI_VERSION
    } else {
        super::ABI_VERSION
    }
}
