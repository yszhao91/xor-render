//! 无IR CookedModule的实际owned逻辑容量；共享Arc由调用目录按一次所有权收费。
use super::{CookedShaderModule, ModuleCompileReport};
use std::mem::size_of;
use xor_xsl::shader_module::ShaderModuleResourceKind as K;
impl CookedShaderModule {
    /// 不包括allocator/RSS/驱动或已释放的编译IR；不是临时编译峰值证明。
    pub fn logical_bytes(&self) -> u64 {
        size_of::<Self>() as u64
            + 2 * size_of::<usize>() as u64
            + self.wgsl.len() as u64
            + 2 * size_of::<usize>() as u64
            + self.report.owned_bytes()
    }
}
impl ModuleCompileReport {
    fn owned_bytes(&self) -> u64 {
        let proof = self.source_proof();
        let mut bytes = proof.main.project_path.capacity() as u64
            + proof.external.capacity() as u64
                * size_of::<crate::ImportedSourceDependency>() as u64;
        bytes += proof
            .external
            .iter()
            .map(|p| p.project_path.capacity() as u64)
            .sum::<u64>();
        bytes += self
            .library_report()
            .map_or(0, |library| library.owned_bytes()) as u64;
        let r = self.reflection();
        bytes += (r.entries.capacity()
            * size_of::<xor_xsl::shader_module::ShaderModuleEntryPoint>()) as u64;
        for e in &r.entries {
            bytes += e.name.capacity() as u64
                + (e.resources.capacity()
                    * size_of::<xor_xsl::shader_module::ShaderModuleResourceUse>())
                    as u64
                + (e.sampling_pairs.capacity()
                    * size_of::<xor_xsl::shader_module::ShaderModuleSamplingPair>())
                    as u64;
        }
        bytes += (r.resources.capacity()
            * size_of::<xor_xsl::shader_module::ShaderModuleResource>()) as u64;
        for r in &r.resources {
            bytes += r.name.as_ref().map_or(0, |s| s.capacity()) as u64 + kind_bytes(&r.kind);
        }
        bytes += (r.overrides.capacity()
            * size_of::<xor_xsl::shader_module::ShaderModuleOverride>()) as u64;
        bytes
            + r.overrides
                .iter()
                .map(|o| o.name.as_ref().map_or(0, |s| s.capacity()) as u64)
                .sum::<u64>()
    }
}
fn kind_bytes(kind: &K) -> u64 {
    match kind {
        K::Texture {
            class: xor_xsl::shader_module::ShaderTextureClass::Storage { naga29_format, .. },
            ..
        } => naga29_format.capacity() as u64,
        K::BindingArray { element, .. } => size_of::<K>() as u64 + kind_bytes(element),
        _ => 0,
    }
}
