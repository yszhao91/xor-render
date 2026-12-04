//! 复用原Shadow PSO构造核及本次真实布局；每个实际槽转移一张原数量票据。
use super::*;
use crate::canvas_wgpu::{
    scene::{
        material_programs::ProgramCapacityLease,
        pipeline::{self, ScenePipelines},
    },
    CanvasRenderError,
};
pub(super) fn prepare(
    device: &wgpu::Device,
    p: &ScenePipelines,
    pending: PendingShadow,
    local_raster: Option<&wgpu::BindGroupLayout>,
    capacity: &mut Option<ProgramCapacityLease>,
) -> Result<BTreeMap<ShadowKey, Arc<ShadowFamily>>, CanvasRenderError> {
    let first = pending.missing[0];
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor author Mask same Shadow geometry"),
        source: pending
            .source
            .into_gpu(Some(&pending.program), p.shader_target)?,
    });
    let wind_layout = first.wind.then(|| {
        p.wind_uniform_layout()
            .cloned()
            .unwrap_or_else(|| pipeline::bindings::uniform_layout_with_wind(device, true))
    });
    let uniform = wind_layout.as_ref().unwrap_or(&p.uniform_layout);
    let raster = if first.local {
        Some(
            local_raster.ok_or(CanvasRenderError::ProgramPreparationFailed {
                stage: "author local shadow raster",
                reason: "作者局部阴影必须借用同事务实际Raster布局".into(),
            })?,
        )
    } else {
        p.shadow_raster_layout()
    };
    let draw = pending
        .missing
        .iter()
        .any(|k| k.visible)
        .then(|| crate::canvas_wgpu::scene::visibility::raster::draw_layout(device));
    let create_layout = |visible| {
        let groups = [
            Some(uniform),
            Some(&p.material_layout),
            raster,
            draw.as_ref(),
        ];
        let count = if visible {
            4
        } else if raster.is_some() {
            3
        } else {
            2
        };
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor author Mask Shadow same actual layouts"),
            bind_group_layouts: &groups[..count],
            immediate_size: 0,
        })
    };
    let direct_layout = create_layout(false);
    let visible_layout = draw.as_ref().map(|_| create_layout(true));
    let mut variants = BTreeMap::new();
    for key in pending.missing {
        let layout = if key.visible {
            visible_layout.as_ref().expect("真实间接布局")
        } else {
            &direct_layout
        };
        let pipeline = pipeline::passes::shadow_pipeline(
            device,
            &shader,
            layout,
            p.shadow_depth_bias,
            "Xor author Mask shared Shadow raster",
            pipeline::raster::primitive(key.raster == 2, key.raster == 1),
            true,
            key.visible,
            !key.local && p.shadow_cascades,
        );
        let lease = capacity
            .as_mut()
            .expect("作者阴影真实PSO已联合预付")
            .split(1);
        let owner = AuthorProgramOwner::new(pending.program.clone(), vec![pipeline.clone()], lease);
        variants.insert(key, Arc::new(ShadowFamily { pipeline, owner }));
    }
    Ok(variants)
}
