//! 每Texture/slab实际owner只收费一次；完成后scratch可退，旧编码保同读取凭证。
use super::super::{
    allocation,
    binding::{EnvironmentBufferBinding, EnvironmentTextureBinding},
    lifetime::CookCompletionToken,
    state::EnvironmentState,
    types::EnvironmentSourceIdentity,
};
use super::{
    plan::{Action, NewPlan, SheenEnvironmentPlan},
    programs::SheenPrograms,
    recipes::{CUBE_MIPS, CUBE_SIZE, ENERGY_SIZE, SheenRecipeKind, SheenRecipes},
};
use std::sync::Arc;

#[derive(Debug)]
pub(super) struct SheenEnergy {
    pub binding: EnvironmentTextureBinding,
    pub completion: CookCompletionToken,
}
#[derive(Debug)]
pub(super) struct SheenVersion {
    pub source: EnvironmentSourceIdentity,
    pub source_version: u64,
    pub cube: EnvironmentTextureBinding,
    pub energy: Arc<SheenEnergy>,
    pub completion: CookCompletionToken,
}
#[derive(Debug)]
pub(super) struct BoundSheenRecipe {
    pub group: wgpu::BindGroup,
    pub offset: u32,
}
#[derive(Debug)]
pub(super) struct SheenScratch {
    pub version: Arc<SheenVersion>,
    pub source_cube: EnvironmentTextureBinding,
    pub slab: EnvironmentBufferBinding,
    pub recipes: SheenRecipes,
    pub programs: Arc<SheenPrograms>,
    pub bound: Vec<BoundSheenRecipe>,
}
pub(super) struct SheenCurrent {
    pub version: Arc<SheenVersion>,
    pub scratch: Option<Arc<SheenScratch>>,
    pub completed_prefix: usize,
    pub batch: Option<super::batch::SheenBatch>,
}

fn create(device: &wgpu::Device, plan: NewPlan, programs: Arc<SheenPrograms>) -> SheenCurrent {
    let usage = wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING;
    let energy = plan.shared_energy.unwrap_or_else(|| {
        Arc::new(SheenEnergy {
            binding: allocation::texture(
                device,
                "Xor Charlie E LUT",
                [ENERGY_SIZE; 2],
                1,
                1,
                usage,
                plan.energy.expect("新E已获准票据"),
            ),
            completion: Default::default(),
        })
    });
    let version = Arc::new(SheenVersion {
        source: plan.source.source.clone(),
        source_version: plan.source.version_id,
        cube: allocation::texture(
            device,
            "Xor Charlie Cube",
            [CUBE_SIZE; 2],
            6,
            CUBE_MIPS,
            usage,
            plan.cube,
        ),
        energy,
        completion: Default::default(),
    });
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor Charlie immutable 64B slab"),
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
        .map(|(i, recipe)| {
            let is_cube = recipe.kind == SheenRecipeKind::Cube;
            let destination = if is_cube {
                allocation::single_mip_view(
                    &version.cube.texture,
                    recipe.parameters.counts_origin[3],
                    wgpu::TextureViewDimension::D2Array,
                )
            } else {
                version.energy.binding.view.clone()
            };
            let mut entries = Vec::new();
            if is_cube {
                entries.push(wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&plan.source.source_cube.view),
                });
                entries.push(wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&plan.source.sampler),
                });
            }
            entries.push(wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&destination),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &slab.buffer,
                    offset: 0,
                    size: std::num::NonZeroU64::new(64),
                }),
            });
            BoundSheenRecipe {
                offset: plan.recipes.slab.offset(i),
                group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Xor paired Charlie Cook dependencies"),
                    layout: if is_cube {
                        &programs.cube_layout
                    } else {
                        &programs.energy_layout
                    },
                    entries: &entries,
                }),
            }
        })
        .collect();
    let scratch = Arc::new(SheenScratch {
        source_cube: plan.source.source_cube.clone(),
        slab,
        recipes: plan.recipes,
        programs,
        bound,
        version: version.clone(),
    });
    SheenCurrent {
        version,
        scratch: Some(scratch),
        completed_prefix: 0,
        batch: None,
    }
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn commit_sheen_environment(
        &mut self,
        device: &wgpu::Device,
        plan: SheenEnvironmentPlan,
    ) {
        self.sheen.scheduled_energy = None;
        let scratch = match plan.action {
            Action::Idle => None,
            Action::EnergyNew(n) => {
                self.install_sheen_energy(device, *n, plan.range);
                None
            }
            Action::EnergyReuse(s) => {
                self.schedule_sheen_energy(s, plan.range);
                None
            }
            Action::Reuse(s) => s,
            Action::New(n) => {
                let programs = self
                    .sheen
                    .programs
                    .as_ref()
                    .expect("checked程序已发布")
                    .clone();
                let current = create(device, *n, programs);
                self.sheen.energy = Some(current.version.energy.clone());
                let scratch = current.scratch.clone();
                self.sheen.current = Some(current);
                scratch
            }
        };
        self.sheen.scheduled = scratch.map(|scratch| {
            let token = CookCompletionToken::default();
            self.sheen.current.as_mut().expect("Cook当前版本").batch =
                Some(super::batch::SheenBatch {
                    end: plan.range[1],
                    token: token.clone(),
                });
            super::batch::ScheduledSheen {
                scratch,
                range: plan.range,
                token,
            }
        });
    }
    pub(in crate::canvas_wgpu) fn collect_sheen_completed(&mut self) {
        self.collect_sheen_energy();
        self.sheen.scheduled = None;
        if let Some(current) = &mut self.sheen.current {
            if current.batch.as_ref().is_some_and(|b| b.token.is_ready()) {
                current.completed_prefix = current.batch.take().expect("已完成batch").end;
                if current
                    .scratch
                    .as_ref()
                    .is_some_and(|s| current.completed_prefix == s.recipes.rows.len())
                {
                    current.version.completion.completed();
                    if current
                        .scratch
                        .as_ref()
                        .is_some_and(|s| s.recipes.energy_required)
                    {
                        current.version.energy.completion.completed();
                    }
                }
            }
            if current.version.completion.is_ready() && current.version.energy.completion.is_ready()
            {
                current.scratch = None;
            }
        }
    }
    pub(in crate::canvas_wgpu) fn sheen_memory(&self) -> (u64, u64) {
        let energy = self
            .sheen
            .energy
            .as_ref()
            .map_or(0, |e| e.binding.lease.bytes());
        let cube = self
            .sheen
            .current
            .as_ref()
            .map_or(0, |c| c.version.cube.lease.bytes());
        let scratch = self
            .sheen
            .current
            .as_ref()
            .and_then(|c| c.scratch.as_ref())
            .map_or(0, |s| s.slab.lease.bytes());
        let energy_scratch = self
            .sheen
            .pending_energy
            .as_ref()
            .map_or(0, |e| e.scratch.slab.lease.bytes());
        (
            energy + cube + scratch + energy_scratch,
            scratch + energy_scratch,
        )
    }
}
