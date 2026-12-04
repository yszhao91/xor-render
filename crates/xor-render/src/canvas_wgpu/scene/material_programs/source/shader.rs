//! 冷候选只保可信宿主及typed绑定计划；所有最终文本变换后才借Core链接，不持IR银行。
use super::super::directory::error;
use crate::canvas_wgpu::CanvasRenderError;
#[cfg(not(target_arch = "wasm32"))]
use std::borrow::Cow;
use std::sync::Arc;
use xor_asset::CompiledMaterialProgram;
use xor_xsl::{native_wgsl::SurfaceHostBindings, shader_module::ShaderModuleTarget};

#[derive(Clone, Debug)]
#[cfg_attr(not(test), derive(PartialEq, Eq))]
pub(in crate::canvas_wgpu::scene) struct ProgramShaderSource {
    host: String,
    #[cfg(test)]
    test_group: Option<u64>,
    link: HostLink,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum HostLink {
    Builtin,
    Surface([u8; 32], Arc<SurfaceHostBindings>),
    Mask([u8; 32]),
}
impl ProgramShaderSource {
    pub(super) fn new(host: String, native: Option<([u8; 32], Arc<SurfaceHostBindings>)>) -> Self {
        Self {
            host,
            link: native.map_or(HostLink::Builtin, |(id, bindings)| {
                HostLink::Surface(id, bindings)
            }),
            #[cfg(test)]
            test_group: None,
        }
    }
    pub(in crate::canvas_wgpu::scene) fn trusted(host: String) -> Self {
        Self::new(host, None)
    }
    pub(super) fn mask_only(host: String, digest: [u8; 32]) -> Self {
        Self {
            link: HostLink::Mask(digest),
            ..Self::trusted(host)
        }
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn host(&self) -> &str {
        &self.host
    }
    pub(in crate::canvas_wgpu::scene) fn map_host(
        self,
        change: impl FnOnce(String) -> String,
    ) -> Self {
        Self {
            host: change(self.host),
            link: self.link,
            #[cfg(test)]
            test_group: self.test_group,
        }
    }
    /// 仅诊断上下文；不参与原相等、摘要、key或作者内容。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn with_test_observation(
        mut self,
        group: Option<u64>,
    ) -> Self {
        self.test_group = group;
        self
    }
    /// 仅原Graph诊断的后续文本装配可取出host；Native缺少typed绑定不能落零桩GPU。
    #[cfg(feature = "gpu-diagnostics")]
    pub(in crate::canvas_wgpu::scene) fn into_host(self) -> Result<String, CanvasRenderError> {
        if self.link != HostLink::Builtin {
            return Err(error("Native宿主计划必须经过Core链接，不能当已完成WGSL"));
        }
        Ok(self.host)
    }
    /// 不创建PSO或保IR；调用方仍在原checked准备/容量票据内消费最终ShaderSource。
    pub(in crate::canvas_wgpu::scene) fn into_gpu(
        self,
        program: Option<&CompiledMaterialProgram>,
        target: Option<ShaderModuleTarget>,
    ) -> Result<wgpu::ShaderSource<'static>, CanvasRenderError> {
        let (program_digest, bindings) = match self.link {
            HostLink::Surface(id, bindings) => (id, bindings),
            HostLink::Mask(id) => {
                if program.is_none_or(|p| p.digest() != id || !super::program_has_mask(p)) {
                    return Err(error("投影遮罩与真实作者程序摘要不同"));
                }
                return Ok(wgpu::ShaderSource::Wgsl(self.host.into()));
            }
            HostLink::Builtin => {
                if program.is_some_and(|p| p.as_wgsl().is_some()) {
                    return Err(error("Native程序丢失可信host绑定计划"));
                }
                return Ok(wgpu::ShaderSource::Wgsl(self.host.into()));
            }
        };
        if program.is_none_or(|p| p.digest() != program_digest) {
            return Err(error("Native host计划与原作者摘要不同"));
        }
        let author = program
            .and_then(CompiledMaterialProgram::as_wgsl)
            .ok_or_else(|| error("Native host计划缺少同版作者程序"))?;
        let target = target.ok_or_else(|| error("Native host缺少已初始化的同设备目标资格"))?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            #[cfg(test)]
            let observation =
                crate::canvas_wgpu::scene::program_preparation::test_observation::begin_native(
                    self.test_group,
                    author,
                    &self.host,
                    &bindings,
                    target,
                );
            let result = xor_xsl::native_wgsl::link_host(
                author,
                &self.host,
                &bindings,
                target,
                Default::default(),
            );
            #[cfg(test)]
            crate::canvas_wgpu::scene::program_preparation::test_observation::finish(
                observation,
                result.is_ok(),
                || serde_json::json!({"error":result.as_ref().err().map(ToString::to_string)}),
            );
            let module = result.map_err(|e| error(&format!("Native Surface IR链接失败：{e}")))?;
            Ok(wgpu::ShaderSource::Naga(Cow::Owned(module)))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let source = xor_xsl::native_wgsl::link_host_wgsl(
                author,
                &self.host,
                &bindings,
                target,
                Default::default(),
            )
            .map_err(|e| error(&format!("Native Surface portable导出失败：{e}")))?;
            Ok(wgpu::ShaderSource::Wgsl(source.into()))
        }
    }
}

#[cfg(test)]
impl PartialEq for ProgramShaderSource {
    fn eq(&self, other: &Self) -> bool {
        self.host == other.host && self.link == other.link
    }
}
#[cfg(test)]
impl Eq for ProgramShaderSource {}
