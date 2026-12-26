//! 单程序Surface增量装配；原Raster工厂与票据仍只有一份。
use super::*;
use crate::canvas_wgpu::scene::{
    material_programs::AuthorProgramOwner,
    surface_outputs::{author::SurfaceAuthorInput, programs::SurfaceVariant},
};
pub(in crate::canvas_wgpu::scene::surface_outputs) fn create_author(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
    identity_layout: Option<Arc<wgpu::BindGroupLayout>>,
    dynamic: bool,
    author: Option<SurfaceAuthorInput>,
) -> Result<SurfaceProducerProgram, crate::canvas_wgpu::CanvasRenderError> {
    create_author_with_wind(
        device,
        pipelines,
        outputs,
        temporal_aa,
        identity_layout,
        dynamic,
        author,
        false,
    )
}
#[expect(
    clippy::too_many_arguments,
    reason = "静态Wind族不增加原ABI/动态偏移，仅选同实际GPU入口"
)]
pub(in crate::canvas_wgpu::scene::surface_outputs) fn create_author_with_wind(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
    identity_layout: Option<Arc<wgpu::BindGroupLayout>>,
    dynamic: bool,
    author: Option<SurfaceAuthorInput>,
    wind: bool,
) -> Result<SurfaceProducerProgram, crate::canvas_wgpu::CanvasRenderError> {
    let Some(mut author) = author else {
        return create_bare(
            device,
            pipelines,
            RasterRequest {
                outputs,
                temporal_aa,
                identity_layout,
                dynamic,
                wind,
                author: None,
                controlled: false,
            },
        );
    };
    let mut result = match author.descriptor.previous.as_ref() {
        Some(previous) => (**previous).clone(),
        None => create_bare(
            device,
            pipelines,
            RasterRequest {
                outputs,
                temporal_aa,
                identity_layout,
                dynamic,
                wind,
                author: None,
                controlled: false,
            },
        )?,
    };
    result.specialized = std::mem::take(&mut author.descriptor.retained);
    let mut sources = author.descriptor.specialized.iter().peekable();
    while let Some((key, source)) = sources.next() {
        let prefix = (key.0, key.1, key.2);
        let mut mask = 1 << key.3;
        while sources
            .peek()
            .is_some_and(|(key, _)| (key.0, key.1, key.2) == prefix)
        {
            mask |= 1 << sources.next().expect("peek已证实").0 .3;
        }
        let descriptor = author.descriptor.variant(source);
        let slots = create_authored_slots(
            device,
            pipelines,
            RasterRequest {
                outputs,
                temporal_aa,
                identity_layout: Some(result.identity_layout.clone()),
                dynamic,
                wind,
                author: Some(&descriptor),
                controlled: source.controlled,
            },
            mask,
        )?;
        for (raster, slot) in slots.into_iter().enumerate() {
            let Some((direct, visible)) = slot else {
                continue;
            };
            let handles = std::iter::once(direct.clone())
                .chain(visible.iter().cloned())
                .collect::<Vec<_>>();
            let lease = author
                .capacity
                .as_mut()
                .expect("新增实际作者槽已预付")
                .split(handles.len() as u32);
            let owner = AuthorProgramOwner::new(source.program.clone(), handles, lease);
            result.specialized.insert(
                (prefix.0, prefix.1, prefix.2, raster as u8),
                SurfaceVariant {
                    complete: source.source.host().contains("// XOR_COMPLETE_TERRAIN"),
                    direct,
                    visible,
                    owner,
                },
            );
        }
    }
    assert!(
        author.capacity.as_ref().is_none_or(|c| c.count() == 0),
        "实际新增句柄精确核销"
    );
    result.passthrough = author.descriptor.passthrough;
    result.author_demand = Some(author.descriptor.demand.snapshot());
    Ok(result)
}
