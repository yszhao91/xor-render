//! 当前所有owner按allocation去重；旧host/plan票据留在live，不把逻辑容量叫VRAM。
use super::super::{
    cache::{CookScratch, HdrCurrent},
    state::EnvironmentState,
};
use crate::{canvas_wgpu::resource_budget::ResourceLease, production::EnvironmentMemory};

struct LeaseSet<'a> {
    values: [Option<&'a ResourceLease>; 64],
    len: usize,
}

impl<'a> LeaseSet<'a> {
    fn add(&mut self, lease: &'a ResourceLease) {
        if self.values[..self.len]
            .iter()
            .flatten()
            .any(|old| old.same_allocation(lease))
        {
            return;
        }
        // global、两Probe和单候选最多固定64个角色；增加角色必须同时审查这个固定上限。
        assert!(self.len < self.values.len(), "环境资源角色超过固定容量");
        self.values[self.len] = Some(lease);
        self.len += 1;
    }
    fn bytes(&self) -> u64 {
        self.values[..self.len]
            .iter()
            .flatten()
            .map(|lease| lease.bytes())
            .sum()
    }
}

fn scratch<'a>(leases: &mut LeaseSet<'a>, scratch: &'a CookScratch) {
    for lease in [
        &scratch.panorama.lease,
        &scratch.source_cube.lease,
        &scratch.projection_radiance.lease,
        &scratch.projection_directions.lease,
        &scratch.slab.lease,
    ] {
        leases.add(lease);
    }
}

fn hdr<'a>(leases: &mut LeaseSet<'a>, current: &'a HdrCurrent) {
    for lease in [
        &current.version.diffuse.lease,
        &current.version.source_cube.lease,
        &current.version.prefilter.lease,
        &current.version.params.lease,
        &current.version.dfg.binding.lease,
    ] {
        leases.add(lease);
    }
    if let Some(value) = &current.scratch {
        scratch(leases, value);
    }
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene::environment) fn bounded_memory(&self) -> EnvironmentMemory {
        // 资源角色数固定小于64，不随材质/对象增长；这里只观察凭证不延长owner。
        let mut leases = LeaseSet {
            values: [None; 64],
            len: 0,
        };
        let fallback = self.bank.as_ref().map_or(0, |bank| {
            for lease in [&bank.black.lease, &bank.zero_dfg.lease, &bank.params.lease] {
                leases.add(lease);
            }
            bank.black.lease.bytes() + bank.zero_dfg.lease.bytes() + bank.params.lease.bytes()
        });
        if let Some(value) = &self.dfg {
            leases.add(&value.binding.lease);
        }
        if let Some(value) = &self.hdr {
            hdr(&mut leases, value);
        }
        let mut scratch_bytes = 0;
        if let Some(value) = &self.stream.candidate {
            hdr(&mut leases, &value.current);
            scratch_bytes = value
                .current
                .scratch
                .as_ref()
                .map_or(0, |value| value.logical_bytes());
        }
        for active in self.probes.active.iter().flatten() {
            for lease in [
                &active.version.diffuse.lease,
                &active.version.source_cube.lease,
                &active.version.prefilter.lease,
                &active.version.params.lease,
                &active.version.dfg.binding.lease,
            ] {
                leases.add(lease);
            }
        }
        if let Some(value) = &self.probes.candidate {
            hdr(&mut leases, &value.work.current);
            scratch_bytes += value
                .work
                .current
                .scratch
                .as_ref()
                .map_or(0, |s| s.logical_bytes());
        }
        if let Some(value) = &self.hdr {
            scratch_bytes += value.scratch.as_ref().map_or(0, |s| s.logical_bytes());
        }
        // Charlie只新增Cube/E/slab；原source已由HDR集合统计，旧读者仍在live。
        let (sheen_current, sheen_scratch) = self.sheen_memory();
        let current = leases.bytes() + sheen_current;
        scratch_bytes += sheen_scratch;
        let live = self.budget.used_bytes();
        EnvironmentMemory {
            current_capacity_bytes: current,
            live_capacity_bytes: live,
            retained_capacity_bytes: live.saturating_sub(current),
            budget_bytes: self.budget.limit_bytes(),
            current_scratch_capacity_bytes: scratch_bytes,
            fallback_capacity_bytes: fallback,
        }
    }
}
