//! 固定输出组合的真实PSO，不把资源COW误计为程序重新创建。
use crate::canvas::CanvasAuxiliaryOutputs;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct SurfaceProducerProgram {
    pub(super) native_lines: Option<wgpu::RenderPipeline>,
    pub(super) author_demand: Option<([u8; 32], [bool; 512], u8, bool)>,
    pub(super) passthrough: std::collections::BTreeSet<[u8; 32]>,
    pub(super) specialized: std::collections::BTreeMap<super::author::VariantKey, SurfaceVariant>,
    pub(super) outputs: CanvasAuxiliaryOutputs,
    // 与常规光栅共用一个模块，按相同的直接/可见列表、双面与镜像槽选择。
    pub(super) coverage: Option<CoveragePipelines>,
    pub(super) winner: Option<CoveragePipelines>,
    pub(super) direct: [wgpu::RenderPipeline; 4],
    pub(super) visible: Option<[wgpu::RenderPipeline; 4]>,
    pub(super) identity_layout: Arc<wgpu::BindGroupLayout>,
    pub(super) empty_identity: Option<wgpu::BindGroup>,
    pub(super) motion_layout: Option<wgpu::BindGroupLayout>,
}
#[derive(Clone)]
pub(super) struct CoveragePipelines {
    pub direct: [wgpu::RenderPipeline; 4],
    pub visible: Option<[wgpu::RenderPipeline; 4]>,
}
impl CoveragePipelines {
    pub(super) fn select(&self, indirect: bool, raster: u8) -> &wgpu::RenderPipeline {
        let variants = if indirect {
            self.visible.as_ref().expect("深度与表面须共享可见列表资格")
        } else {
            &self.direct
        };
        &variants[usize::from(raster)]
    }
}

#[derive(Clone)]
pub(super) struct SurfaceVariant {
    pub(super) complete: bool,
    pub direct: wgpu::RenderPipeline,
    pub visible: Option<wgpu::RenderPipeline>,
    pub owner: Arc<super::super::material_programs::AuthorProgramOwner>,
}
impl SurfaceProducerProgram {
    pub(super) fn pipeline_count(&self) -> u32 {
        (4 + u32::from(self.visible.is_some()) * 4)
            * (1 + u32::from(self.coverage.is_some()) + u32::from(self.winner.is_some()))
            + self
                .specialized
                .values()
                .map(|v| 1 + u32::from(v.visible.is_some()))
                .sum::<u32>()
    }
    /// 同一GPU资源/程序身份也用于Count分段，不能以每实例selector调用含导数模块。
    pub(super) fn get_for_material(
        &self,
        indirect: bool,
        double_sided: bool,
        mirrored: bool,
        key: &super::super::materials::MaterialBindingKey,
    ) -> &wgpu::RenderPipeline {
        if let Some(digest) = key.program_digest() {
            let family = super::import_resources::family(key);
            let raster = super::super::pipeline::raster::slot(double_sided, mirrored);
            let variant =
                self.specialized
                    .get(&(digest, family, key.control_key().is_some(), raster));
            let Some(variant) = variant else {
                assert!(
                    self.passthrough.contains(&digest),
                    "未知作者Surface资格不得静默退回内建"
                );
                return self.get(indirect, double_sided, mirrored);
            };
            return if indirect {
                variant.visible.as_ref().expect("实际Visible作者槽须先准入")
            } else {
                &variant.direct
            };
        }
        self.get(indirect, double_sided, mirrored)
    }
    pub(super) fn get(
        &self,
        indirect: bool,
        double_sided: bool,
        mirrored: bool,
    ) -> &wgpu::RenderPipeline {
        let variants = if indirect {
            self.visible.as_ref().expect("可见列表须有同设备实际VS入口")
        } else {
            &self.direct
        };
        &variants[usize::from(double_sided) * 2 + usize::from(mirrored)]
    }
}

pub(super) struct ResolveProgram {
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) pipeline: wgpu::RenderPipeline,
}
pub(super) struct SurfaceOutputProgram {
    pub(super) producer: Arc<SurfaceProducerProgram>,
    pub(super) resolve: Arc<ResolveProgram>,
}

pub(super) fn producer_key(outputs: CanvasAuxiliaryOutputs, temporal_aa: bool) -> usize {
    usize::from(outputs.normal_roughness)
        | usize::from(outputs.object_id) << 1
        | usize::from(outputs.motion_vectors) << 2
        | usize::from(temporal_aa) << 3
}

// 内部预测深度不占作者AOV bit，但必须进入真实附件/解析PSO身份。
pub(super) fn resolve_key(outputs: CanvasAuxiliaryOutputs, temporal_aa: bool) -> usize {
    outputs.bits() as usize | usize::from(temporal_aa) << 4
}
