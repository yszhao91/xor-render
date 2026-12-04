//! 图从同一未来票据和绝对dispatch描述构建；未commit没有伪造Texture或资产key。
use super::{
    plan::{Action, SheenEnvironmentPlan},
    recipes::{CUBE_MIPS, CUBE_SIZE, ENERGY_SIZE, SheenRecipeKind, SheenRecipes},
};
use crate::canvas_wgpu::resource_budget::ResourceLease;

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct SheenGraphTexture {
    pub lease: ResourceLease,
    pub extent: [u32; 2],
    pub layers: u32,
    pub mips: u32,
}
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct SheenGraphDispatch {
    pub kind: SheenRecipeKind,
    pub mip: u32,
    pub face: u32,
    pub origin: [u32; 2],
    pub groups: [u32; 3],
    pub parameter_offset: u32,
    pub evaluations: u64,
}
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct SheenPlannedGraph {
    pub source: Option<SheenGraphTexture>,
    pub cube: Option<SheenGraphTexture>,
    pub energy: SheenGraphTexture,
    pub parameters: ResourceLease,
    pub recipes: Vec<SheenGraphDispatch>,
}

fn dispatches(recipes: &SheenRecipes, range: [usize; 2]) -> Vec<SheenGraphDispatch> {
    recipes.rows[range[0]..range[1]]
        .iter()
        .enumerate()
        .map(|(local, r)| {
            let i = local + range[0];
            SheenGraphDispatch {
                kind: r.kind,
                mip: r.parameters.counts_origin[3],
                face: r.parameters.extent_face_mip[2],
                origin: [r.parameters.counts_origin[1], r.parameters.counts_origin[2]],
                groups: r.groups,
                parameter_offset: recipes.slab.offset(i),
                evaluations: r.evaluations,
            }
        })
        .collect()
}
fn graph(
    source: ResourceLease,
    source_layout: [u32; 2],
    cube: ResourceLease,
    energy: ResourceLease,
    parameters: ResourceLease,
    recipes: &SheenRecipes,
    range: [usize; 2],
) -> SheenPlannedGraph {
    SheenPlannedGraph {
        source: Some(SheenGraphTexture {
            lease: source,
            extent: [source_layout[0]; 2],
            layers: 6,
            mips: source_layout[1],
        }),
        cube: Some(SheenGraphTexture {
            lease: cube,
            extent: [CUBE_SIZE; 2],
            layers: 6,
            mips: CUBE_MIPS,
        }),
        energy: SheenGraphTexture {
            lease: energy,
            extent: [ENERGY_SIZE; 2],
            layers: 1,
            mips: 1,
        },
        parameters,
        recipes: dispatches(recipes, range),
    }
}
impl SheenEnvironmentPlan {
    pub(in crate::canvas_wgpu) fn planned_graph(&self) -> Option<SheenPlannedGraph> {
        let energy_graph = |energy: ResourceLease,
                            parameters: ResourceLease,
                            recipes: &SheenRecipes| SheenPlannedGraph {
            source: None,
            cube: None,
            energy: SheenGraphTexture {
                lease: energy,
                extent: [ENERGY_SIZE; 2],
                layers: 1,
                mips: 1,
            },
            parameters,
            recipes: dispatches(recipes, self.range),
        };
        match &self.action {
            Action::EnergyNew(n) => {
                Some(energy_graph(n.energy.clone(), n.slab.clone(), &n.recipes))
            }
            Action::EnergyReuse(s) => Some(energy_graph(
                s.energy.binding.lease.clone(),
                s.slab.lease.clone(),
                &s.recipes,
            )),
            Action::New(n) => Some(graph(
                n.source.source_cube.lease.clone(),
                [
                    n.source.layout.source_cube_size,
                    n.source.layout.source_mip_count,
                ],
                n.cube.clone(),
                n.energy.clone().unwrap_or_else(|| {
                    n.shared_energy
                        .as_ref()
                        .expect("复用E票据")
                        .binding
                        .lease
                        .clone()
                }),
                n.slab.clone(),
                &n.recipes,
                self.range,
            )),
            Action::Reuse(Some(s)) => {
                let r = s.recipes.rows[0].parameters.source_layout;
                Some(graph(
                    s.source_cube.lease.clone(),
                    [r[2], r[3]],
                    s.version.cube.lease.clone(),
                    s.version.energy.binding.lease.clone(),
                    s.slab.lease.clone(),
                    &s.recipes,
                    self.range,
                ))
            }
            _ => None,
        }
    }
}
