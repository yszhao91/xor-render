//! Cook成功后保有界生成源，通用IR在原Importer编译窗口结束即释放。
use super::{wire, CheckedModule, ModuleCompileReport, ShaderModuleLanguage};
use crate::ImportResult;
use std::sync::Arc;
use xor_xsl::shader_module::ShaderModuleTarget;

/// 只能由同次原Cook构造的可执行作者来源；不是设备Ready、IR缓存或GPU句柄。
/// Host借本源请求期重编/特化，成功创建程序后无需保留本对象。
#[derive(Debug)]
pub struct CookedShaderModule {
    pub(super) report: ModuleCompileReport,
    pub(super) wgsl: Arc<str>,
    pub(super) compiler: [u8; 32],
}
impl CookedShaderModule {
    // 只由同crate的Material用途适配在Proof/Module验证后构造，独立发布合同不放宽。
    pub(crate) fn from_material_parts(
        report: ModuleCompileReport,
        source: &str,
        compiler: [u8; 32],
    ) -> Self {
        Self {
            report,
            wgsl: Arc::from(source),
            compiler,
        }
    }
    pub(crate) fn from_checked(
        imported: ImportResult,
        target: ShaderModuleTarget,
        language: ShaderModuleLanguage,
        checked: CheckedModule,
    ) -> Self {
        let artifact = wire::decode(&imported.data).expect("原Module Importer已证明完整wire");
        let compiler = artifact.compiler;
        let wgsl = Arc::from(artifact.source);
        Self {
            report: ModuleCompileReport::from_checked(imported, target, language, checked),
            wgsl,
            compiler,
        }
    }
    /// 原资产成功版本、来源与CPU反射；不得据此跳过实际设备准入。
    pub fn report(&self) -> &ModuleCompileReport {
        &self.report
    }
    /// 同次Cook验证生成的完整Module源，不是外部未经证明的WGSL字符串。
    pub fn wgsl(&self) -> &str {
        &self.wgsl
    }
    /// 原编译器语义身份，Host不得把另一版本的Cook当成当前可信结果。
    pub fn compiler_fingerprint(&self) -> [u8; 32] {
        self.compiler
    }
    /// 消耗同次Cook的有界生成源，只保留原检查报告；不再持有可执行源。
    pub fn into_report(self) -> ModuleCompileReport {
        self.report
    }
}
