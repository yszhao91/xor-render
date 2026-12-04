//! 只让实际batch访问的allocation进入命令读者；整版当前owner另按真实寿命计费。
use super::super::{cache::CookScratch, state::EnvironmentState};
use super::access::AccessRole;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene::environment) fn retain_bounded_cook(
        &self,
        scratch: &CookScratch,
        uploads: &mut FrameUploads<'_>,
    ) {
        for lease in self.accessed_cook_leases(scratch).into_iter().flatten() {
            uploads.retain_frame_resource(lease.clone());
        }
    }

    /// 固定八角色只借用票据；生产命令与测试paired BG观察共用真实依赖集合。
    pub(in crate::canvas_wgpu::scene::environment) fn accessed_cook_leases<'a>(
        &self,
        scratch: &'a CookScratch,
    ) -> [Option<&'a ResourceLease>; 8] {
        let (access, _, _) = self.stream.graph.as_ref().expect("获准Cook有真实访问合同");
        let mut used = [false; 8];
        for value in &access.accesses {
            used[match value.role {
                AccessRole::Panorama => 0,
                AccessRole::SourceCube => 1,
                AccessRole::ProjectionRadiance => 2,
                AccessRole::ProjectionDirections => 3,
                AccessRole::RecipeParameters => 4,
                AccessRole::Diffuse => 5,
                AccessRole::Prefilter => 6,
                AccessRole::Dfg => 7,
            }] = true;
        }
        let leases = [
            &scratch.panorama.lease,
            &scratch.source_cube.lease,
            &scratch.projection_radiance.lease,
            &scratch.projection_directions.lease,
            &scratch.slab.lease,
            &scratch.output_leases[0],
            &scratch.output_leases[1],
            &scratch.output_leases[2],
        ];
        std::array::from_fn(|index| used[index].then_some(leases[index]))
    }
}
