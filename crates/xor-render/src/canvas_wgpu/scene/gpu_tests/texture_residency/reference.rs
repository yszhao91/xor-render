//! 严格参考走独立裁尾作者快照的Full上传；原FullView/Clamp只观察采样域差异。
use super::{fixture as f, *};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::pipeline::ScenePipelines};
use std::collections::HashMap;

/// 正常Full上传给定独立作者快照，不接被测tail缓存或计划。
fn uploaded(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    mut config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    config.material_texture_residency = MaterialTextureResidencyPolicy::Full;
    let mut reference = f::renderer(context, scene, assets, config);
    f::draw(&mut reference, context);
    reference
}

fn by_key(assets: &RenderAssetSnapshot, firsts: [u32; 5]) -> HashMap<String, u32> {
    assert_eq!(assets.textures.len(), firsts.len());
    assets
        .textures
        .iter()
        .zip(firsts)
        .map(|(asset, first)| (asset.key.clone(), first))
        .collect()
}

/// 原作者裁尾快照正常Full上传；同物理smallDescriptor及原作者独立48B作严格参考。
pub(super) fn reference(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    firsts: [u32; 5],
    pipelines: &ScenePipelines,
) -> (WgpuCanvasRenderer, Vec<(wgpu::TextureView, ResourceLease)>) {
    let firsts = by_key(assets, firsts);
    let mut oracle = assets.clone();
    for asset in &mut oracle.textures {
        // 只读公开作者层，不用TextureCache、TexturePlan或被测物理描述生成答案。
        asset.mips = asset.mips[firsts[&asset.key] as usize..].to_vec();
        asset.validate().unwrap();
    }
    let mut reference = uploaded(context, scene, &oracle, config);
    reference.scene.pipelines = pipelines.clone();
    let owners = reference
        .scene
        .materials
        .as_mut()
        .unwrap()
        .test_reference_authored_tail(
            context.device(),
            &reference.scene.pipelines.material_layout,
            assets,
            &firsts,
            reference.scene.instance_buffers.resource_budget(),
        );
    let cache = reference.scene.materials.as_ref().unwrap();
    for descriptor in cache.texture_graph_layout().iter() {
        let asset = oracle.texture(&descriptor.key).unwrap();
        assert_eq!(
            descriptor.extent,
            [asset.mips[0].width, asset.mips[0].height]
        );
        assert_eq!(descriptor.mip_count as usize, asset.mips.len());
        assert_eq!(
            descriptor.first_source_mip, 0,
            "图目录必须描述真实裁尾作者Full上传"
        );
    }
    (reference, owners)
}

/// 原Full资源baseMip View保留给独立诊断；不作为严格Grad图像等价前提。
pub(super) fn full_view_reference(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    firsts: [u32; 5],
    pipelines: &ScenePipelines,
) -> (WgpuCanvasRenderer, Vec<(wgpu::TextureView, ResourceLease)>) {
    let mut reference = uploaded(context, scene, assets, config);
    reference.scene.pipelines = pipelines.clone();
    let owners = reference
        .scene
        .materials
        .as_mut()
        .unwrap()
        .test_reference_views(
            context.device(),
            &reference.scene.pipelines.material_layout,
            assets,
            &by_key(assets, firsts),
            reference.scene.instance_buffers.resource_budget(),
        );
    (reference, owners)
}

/// 保留原13bindings参考，只作独立精度观测，不冒充逐字节等价合同。
pub(super) fn clamp_reference(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    firsts: [u32; 5],
) -> (WgpuCanvasRenderer, Vec<wgpu::Sampler>) {
    let mut reference = uploaded(context, scene, assets, config);
    reference.scene.pipelines = ScenePipelines::test_sampling_reference(
        context.device(),
        config,
        reference.scene.pipelines.environment_flavor,
    );
    let samplers = reference
        .scene
        .materials
        .as_mut()
        .unwrap()
        .test_reference_samplers(
            context.device(),
            &reference.scene.pipelines.material_layout,
            &by_key(assets, firsts),
        );
    (reference, samplers)
}
