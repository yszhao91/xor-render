//! 统一源/IR/发射形状收费；是保守准入合同，不宣称为RSS或Shader执行次数上界。
use xor_base::{XorError, XorResult};

/// 原生作者UTF-8源码硬上界，供有界serde和包读取共用。
pub const MAX_SOURCE_BYTES: usize = 65_536;
pub(super) const MAX_IR_ITEMS: usize = 262_144;
pub(super) const MAX_EMITTED_BYTES: usize = 1_048_576;

// 源含解析字符串/名字暂存；IR含Arena、span、向量与验证表；发射含writer与重解析暂存。
// 用同一收费核区分保留形状和编译预付，不能让包侧复制估算或只看小wire。
pub(super) fn shape_bytes(source: usize, ir: usize, emitted: usize) -> u64 {
    source as u64 * 32
        + ir as u64 * 1024
        + emitted as u64 * 2
        + std::mem::size_of::<super::NativeWgslProgram>() as u64
}

/// Native解析前按完整IR/发射硬额度预付工作收费；调用者先保留此额度，再允许serde/Naga分配。
/// 返回的是统一预算合同，不是对分配器、线程栈或进程物理峰值的测量。
pub fn compile_working_bytes(source_bytes: usize) -> XorResult<u64> {
    if source_bytes > MAX_SOURCE_BYTES {
        return Err(XorError::message("原生WGSL作者源码超过64KiB"));
    }
    let parameter_bytes = std::mem::size_of::<crate::MaterialParameterInterface>()
        + crate::parameter_interface::MAX_MATERIAL_PARAMETERS
            * (std::mem::size_of::<crate::MaterialParameterDeclaration>()
                + crate::parameter_interface::MAX_MATERIAL_PARAMETER_NAME_BYTES);
    Ok(shape_bytes(source_bytes, MAX_IR_ITEMS, MAX_EMITTED_BYTES) + parameter_bytes as u64)
}
