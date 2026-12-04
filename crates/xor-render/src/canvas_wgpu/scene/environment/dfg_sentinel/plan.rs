//! 先由实际Device能力生成原完整计划，再整体准入真实LUT和原slab。
use super::{DfgSubmissionSentinel, SentinelRecipe};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::ResourceBudget,
    scene::environment::{
        allocation,
        binding::EnvironmentBufferBinding,
        budget,
        capabilities::EnvironmentCapabilities,
        dispatch::DiffuseDispatch,
        layout::{DFG_SIZE, EnvironmentLayout},
        pipeline::CookPipelines,
        recipes::{RecipeKind, RecipePlan},
    },
};
use std::num::NonZeroU64;

#[derive(Clone, Debug, serde::Serialize)]
pub(in crate::canvas_wgpu::scene) struct DfgSentinelRecipe {
    pub original_index: usize,
    pub parameter_offset: u32,
    pub parameter_bytes: Vec<u8>,
    pub extent_face_mip: [u32; 4],
    pub counts_origin: [u32; 4],
    pub groups: [u32; 3],
    pub evaluations: u64,
}

impl DfgSubmissionSentinel {
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
    ) -> Result<Self, CanvasRenderError> {
        let caps = EnvironmentCapabilities::new(device.limits(), device.features());
        let dispatch = DiffuseDispatch::production_default(&caps);
        let layout = EnvironmentLayout::new(&caps, [1024, 512], 1024 * 512 * 8)?;
        let plan =
            RecipePlan::new_with_dispatch(&layout, &caps, true, 192 * 1024 * 1024, dispatch)?;
        let selected: Vec<_> = plan
            .recipes
            .iter()
            .enumerate()
            .filter(|(_, recipe)| recipe.kind == RecipeKind::Dfg)
            .collect();
        // 低cap若把原DFG进一步拆块，早拒绝这个固定两stripe实验，不造假参数。
        if selected.len() != 2
            || selected.iter().enumerate().any(|(stripe, (_, recipe))| {
                recipe.params.extent_face_mip != [128, 128, 0, 0]
                    || recipe.params.counts_origin != [512, 0, stripe as u32 * 64, 0]
                    || recipe.groups != [16, 8, 1]
                    || recipe.evaluations != 4_194_304
            })
        {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "DFG提交诊断要求实际原计划恰为两条128×64 stripe",
            });
        }
        let (budget, zero) = ResourceBudget::with_initial(256 * 1024 * 1024, 0);
        drop(zero);
        let mut tickets = budget::admit(&budget, &[layout.dfg_bytes, plan.slab.bytes])?.into_iter();
        let output = allocation::texture(
            device,
            "DFG submission sentinel original LUT",
            [DFG_SIZE; 2],
            1,
            1,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            tickets.next().expect("LUT票据已整体准入"),
        );
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("DFG sentinel original full Cook slab"),
            size: plan.slab.bytes,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        plan.slab.initialize(&buffer, &plan.recipes);
        let slab = EnvironmentBufferBinding {
            buffer,
            lease: tickets.next().expect("slab票据已整体准入"),
        };
        // 原生产工厂创建的六PSO仅在实验准备期；实际只dispatch原DFG PSO。
        let pipelines = CookPipelines::new_with_dispatch(device, dispatch);
        let mut bound = Vec::with_capacity(2);
        for (original_index, recipe) in selected {
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("DFG sentinel original binding2/3"),
                layout: &pipelines.dfg_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&output.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &slab.buffer,
                            offset: 0,
                            size: NonZeroU64::new(64),
                        }),
                    },
                ],
            });
            bound.push(SentinelRecipe {
                original_index,
                recipe: recipe.clone(),
                bind_group,
                parameter_offset: plan.slab.offset(original_index),
            });
        }
        Ok(Self {
            pipelines,
            output,
            slab,
            bound,
            budget,
        })
    }
}
