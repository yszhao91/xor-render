//! 实际E-only工厂、连续前缀与完成；同SheenState/原环境账本，不依赖HDR源。
use super::super::{
    allocation, binding::EnvironmentBufferBinding, budget::admit, layout::texture_bytes,
    lifetime::CookCompletionToken, state::EnvironmentState,
};
use super::{
    batch::SheenBatch,
    owner::{BoundSheenRecipe, SheenEnergy},
    plan::{Action, SheenEnvironmentPlan},
    programs::SheenPrograms,
    recipes::{ENERGY_SIZE, SheenRecipes},
};
use crate::canvas_wgpu::{
    CanvasRenderError, resource_budget::ResourceLease, uploads::FrameUploads,
};
use std::sync::Arc;
pub(super) struct NewEnergyPlan {
    pub energy: ResourceLease,
    pub slab: ResourceLease,
    pub recipes: SheenRecipes,
}
pub(super) struct EnergyScratch {
    pub energy: Arc<SheenEnergy>,
    pub slab: EnvironmentBufferBinding,
    pub recipes: SheenRecipes,
    pub programs: Arc<SheenPrograms>,
    pub bound: Vec<BoundSheenRecipe>,
}
pub(super) struct EnergyCurrent {
    pub scratch: Arc<EnergyScratch>,
    pub completed_prefix: usize,
    pub batch: Option<SheenBatch>,
}
pub(super) struct ScheduledEnergy {
    pub scratch: Arc<EnergyScratch>,
    pub range: [usize; 2],
    pub token: CookCompletionToken,
}
impl EnvironmentState {
    pub(super) fn plan_sheen_energy(&self) -> Result<SheenEnvironmentPlan, CanvasRenderError> {
        if let Some(p) = &self.sheen.pending_energy {
            let range = super::batch::range(
                &p.scratch.recipes,
                p.completed_prefix,
                self.update_policy,
                self.max_evaluations,
            )?;
            return Ok(SheenEnvironmentPlan {
                action: Action::EnergyReuse(p.scratch.clone()),
                range,
            });
        }
        let recipes = SheenRecipes::energy(&self.capabilities, self.max_evaluations)?;
        let range = super::batch::range(&recipes, 0, self.update_policy, self.max_evaluations)?;
        let mut leases = admit(
            &self.budget,
            &[texture_bytes([ENERGY_SIZE; 2], 1, 1)?, recipes.slab.bytes],
        )?
        .into_iter();
        Ok(SheenEnvironmentPlan {
            action: Action::EnergyNew(Box::new(NewEnergyPlan {
                energy: leases.next().expect("联合E票据"),
                slab: leases.next().expect("联合slab票据"),
                recipes,
            })),
            range,
        })
    }
    pub(super) fn install_sheen_energy(
        &mut self,
        device: &wgpu::Device,
        plan: NewEnergyPlan,
        range: [usize; 2],
    ) {
        let energy = Arc::new(SheenEnergy {
            binding: allocation::texture(
                device,
                "Xor source independent Charlie E",
                [ENERGY_SIZE; 2],
                1,
                1,
                wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                plan.energy,
            ),
            completion: Default::default(),
        });
        let programs = self
            .sheen
            .programs
            .as_ref()
            .expect("checked两PSO已发布")
            .clone();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor independent Charlie E immutable slab"),
            size: plan.slab.bytes(),
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        {
            let mut mapped = buffer.slice(..).get_mapped_range_mut();
            for (i, row) in plan.recipes.rows.iter().enumerate() {
                let offset = plan.recipes.slab.offset(i) as usize;
                mapped
                    .slice(offset..offset + 64)
                    .copy_from_slice(bytemuck::bytes_of(&row.parameters));
            }
        }
        buffer.unmap();
        let slab = EnvironmentBufferBinding {
            buffer,
            lease: plan.slab,
        };
        let bound = plan
            .recipes
            .rows
            .iter()
            .enumerate()
            .map(|(i, _)| BoundSheenRecipe {
                offset: plan.recipes.slab.offset(i),
                group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Xor independent E paired resources"),
                    layout: &programs.energy_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&energy.binding.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &slab.buffer,
                                offset: 0,
                                size: std::num::NonZeroU64::new(64),
                            }),
                        },
                    ],
                }),
            })
            .collect();
        let scratch = Arc::new(EnergyScratch {
            energy: energy.clone(),
            slab,
            recipes: plan.recipes,
            programs,
            bound,
        });
        self.sheen.energy = Some(energy);
        self.sheen.pending_energy = Some(EnergyCurrent {
            scratch: scratch.clone(),
            completed_prefix: 0,
            batch: None,
        });
        self.schedule_sheen_energy(scratch, range);
    }
    pub(super) fn schedule_sheen_energy(&mut self, scratch: Arc<EnergyScratch>, range: [usize; 2]) {
        let token = CookCompletionToken::default();
        self.sheen.pending_energy.as_mut().expect("E pending").batch = Some(SheenBatch {
            end: range[1],
            token: token.clone(),
        });
        self.sheen.scheduled_energy = Some(ScheduledEnergy {
            scratch,
            range,
            token,
        });
    }
    pub(super) fn collect_sheen_energy(&mut self) {
        self.sheen.scheduled_energy = None;
        if let Some(p) = &mut self.sheen.pending_energy {
            if p.batch.as_ref().is_some_and(|b| b.token.is_ready()) {
                p.completed_prefix = p.batch.take().expect("真实完成E批次").end;
                if p.completed_prefix == p.scratch.recipes.rows.len() {
                    p.scratch.energy.completion.completed();
                }
            }
            if p.scratch.energy.completion.is_ready() {
                self.sheen.pending_energy = None;
            }
        }
    }
    pub(super) fn encode_sheen_energy(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> super::SheenCookExecution {
        let Some(s) = &self.sheen.scheduled_energy else {
            return Default::default();
        };
        if s.range[0] == s.range[1] {
            return Default::default();
        }
        for l in [&s.scratch.energy.binding.lease, &s.scratch.slab.lease] {
            uploads.retain_frame_resource(l.clone());
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Xor real source independent E"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&s.scratch.programs.energy);
            for i in s.range[0]..s.range[1] {
                pass.set_bind_group(0, &s.scratch.bound[i].group, &[s.scratch.bound[i].offset]);
                let [x, y, z] = s.scratch.recipes.rows[i].groups;
                pass.dispatch_workgroups(x, y, z);
            }
        }
        let token = s.token.clone();
        encoder.on_submitted_work_done(move || token.completed());
        super::SheenCookExecution {
            recipe_count: (s.range[1] - s.range[0]) as u32,
            pipeline_bind_calls: 1,
            evaluation_count: s.scratch.recipes.rows[s.range[0]..s.range[1]]
                .iter()
                .map(|r| r.evaluations)
                .sum(),
            energy_cooked: true,
        }
    }
}
