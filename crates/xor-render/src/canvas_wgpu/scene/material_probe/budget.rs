//! 沿原输出账本准入有界诊断；提交回调保活，返回数组独立持有容量。
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceLease},
    scene::{SceneRenderer, material_programs::ProgramCapacityLease},
};
use std::sync::Arc;

pub(super) struct ProbeOwners {
    _temporary: ResourceLease,
    _program: ProgramCapacityLease,
}

impl ProbeOwners {
    pub(super) fn reserve(
        scene: &SceneRenderer,
        quads: usize,
    ) -> Result<(Arc<Self>, ResourceLease), String> {
        let (temporary, capture) = reserve_bytes(&scene.capture_resource_budget(), quads)?;
        let program = scene.reserve_diagnostic_program()?;
        Ok((
            Arc::new(Self {
                _temporary: temporary,
                _program: program,
            }),
            capture,
        ))
    }
}

fn reserve_bytes(
    budget: &ResourceBudget,
    quads: usize,
) -> Result<(ResourceLease, ResourceLease), String> {
    if !(1..=8).contains(&quads) {
        return Err("材质诊断数量必须在1..8".into());
    }
    let rows = quads as u64 * 2;
    // UBO/初始化CPU字节各1040；实际Texture352B/行，读回按512B/行。
    let temporary = 2080 + rows * (352 + 512);
    let capture = rows * 352;
    let mut reservation = budget
        .reserve(temporary + capture)
        .map_err(|e| format!("材质诊断输出预算拒绝：{e:?}"))?;
    Ok((
        reservation
            .lease(temporary)
            .map_err(|e| format!("诊断临时票据：{e:?}"))?,
        reservation
            .lease(capture)
            .map_err(|e| format!("诊断返回票据：{e:?}"))?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terrain_material_probe_capacity_uses_original_live_budget_and_refunds() {
        let required = 21_536;
        let (tight, seed) = ResourceBudget::with_initial(required + 7, 8);
        assert!(reserve_bytes(&tight, 8).is_err());
        assert_eq!(tight.used_bytes(), 8);
        drop(seed);
        let (temporary, capture) = reserve_bytes(&tight, 8).unwrap();
        assert_eq!(tight.used_bytes(), required);
        let gpu_reader = temporary.clone();
        drop(temporary);
        drop(capture);
        assert_eq!(tight.used_bytes(), 15_904);
        drop(gpu_reader);
        assert_eq!(tight.used_bytes(), 0);
        assert!(reserve_bytes(&tight, 0).is_err());
        assert!(reserve_bytes(&tight, 9).is_err());
    }
}
