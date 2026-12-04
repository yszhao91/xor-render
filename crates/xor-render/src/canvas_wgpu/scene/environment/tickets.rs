//! 计划阶段分出真实分配票据；GPU提交没有新的容量或id失败点。
use super::{
    budget::admit,
    layout::{BANK_BYTES, EnvironmentLayout},
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
};

pub(super) struct BankTickets {
    pub black: ResourceLease,
    pub dfg: ResourceLease,
    pub params: ResourceLease,
}

pub(super) struct HdrTickets {
    pub bank: Option<BankTickets>,
    pub diffuse: ResourceLease,
    pub prefilter: ResourceLease,
    pub params: ResourceLease,
    pub dfg: Option<ResourceLease>,
    pub panorama: ResourceLease,
    pub source_cube: ResourceLease,
    pub projection_radiance: ResourceLease,
    pub projection_directions: ResourceLease,
    pub slab: ResourceLease,
}

impl BankTickets {
    fn take(leases: &mut impl Iterator<Item = ResourceLease>) -> Self {
        let bank = Self {
            black: leases.next().expect("整体票据有48B Cube"),
            dfg: leases.next().expect("整体票据有8B DFG"),
            params: leases.next().expect("整体票据有64B参数"),
        };
        debug_assert_eq!(
            bank.black.bytes() + bank.dfg.bytes() + bank.params.bytes(),
            BANK_BYTES
        );
        bank
    }

    pub(super) fn plan(
        budget: &ResourceBudget,
        new_bank: bool,
        replacement_params: bool,
    ) -> Result<(Option<Self>, Option<ResourceLease>, u64), CanvasRenderError> {
        let mut capacities = Vec::new();
        if new_bank {
            capacities.extend([48, 8, 64]);
        }
        if replacement_params {
            capacities.push(64);
        }
        let bytes = capacities.iter().sum();
        let mut leases = admit(budget, &capacities)?.into_iter();
        let bank = new_bank.then(|| Self::take(&mut leases));
        let params = replacement_params.then(|| leases.next().expect("整体票据有新64B参数"));
        debug_assert!(leases.next().is_none());
        Ok((bank, params, bytes))
    }
}

impl HdrTickets {
    pub(super) fn plan(
        budget: &ResourceBudget,
        layout: &EnvironmentLayout,
        slab_bytes: u64,
        new_bank: bool,
        new_dfg: bool,
    ) -> Result<(Self, u64), CanvasRenderError> {
        let mut capacities = Vec::new();
        if new_bank {
            capacities.extend([48, 8, 64]);
        }
        capacities.extend([layout.diffuse_bytes, layout.prefilter_bytes, 64]);
        if new_dfg {
            capacities.push(layout.dfg_bytes);
        }
        capacities.extend([
            layout.panorama_bytes,
            layout.source_cube_bytes,
            layout.projection_radiance_bytes,
            layout.projection_directions_bytes,
            slab_bytes,
        ]);
        let bytes = capacities
            .iter()
            .try_fold(0_u64, |sum, &n| sum.checked_add(n))
            .ok_or(CanvasRenderError::EnvironmentCapacityOverflow)?;
        let mut leases = admit(budget, &capacities)?.into_iter();
        let bank = new_bank.then(|| BankTickets::take(&mut leases));
        let diffuse = leases.next().expect("整体票据有diffuse");
        let prefilter = leases.next().expect("整体票据有prefilter");
        let params = leases.next().expect("整体票据有参数");
        let dfg = new_dfg.then(|| leases.next().expect("整体票据有DFG"));
        let panorama = leases.next().expect("整体票据有全景");
        let source_cube = leases.next().expect("整体票据有源Cube");
        let projection_radiance = leases.next().expect("整体票据有RGBA32F辐射投影grid");
        let projection_directions = leases.next().expect("整体票据有RGBA32F方向投影grid");
        let slab = leases.next().expect("整体票据有参数slab");
        debug_assert!(leases.next().is_none());
        Ok((
            Self {
                bank,
                diffuse,
                prefilter,
                params,
                dfg,
                panorama,
                source_cube,
                projection_radiance,
                projection_directions,
                slab,
            },
            bytes,
        ))
    }
}
