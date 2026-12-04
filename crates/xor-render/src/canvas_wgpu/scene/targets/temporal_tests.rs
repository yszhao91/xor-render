//! 纯计划合同不模拟GPU复用；检验实际描述费用、预消费身份与取消退款。
use super::*;
use crate::{
    canvas::CanvasAuxiliaryOutputs, canvas_wgpu::resource_budget::ResourceBudget,
    production::SceneMsaaMode,
};

#[test]
fn temporal_target_budget_preflights_predicted_and_true_msaa_reactive_without_early_refund() {
    let outputs = CanvasAuxiliaryOutputs {
        depth: true,
        object_id: true,
        motion_vectors: true,
        ..Default::default()
    };
    let pixels = 97u64 * 65;
    for mode in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let ordinary = FrameTargetLayout::new_with_sampling(
            &wgpu::Limits::default(),
            [97, 65],
            false,
            false,
            mode,
        )
        .unwrap();
        let layout = ordinary
            .with_auxiliary(outputs)
            .unwrap()
            .with_temporal_aa(true)
            .unwrap();
        let samples = u64::from(mode.sample_count());
        let reactive = if samples > 1 { samples + 1 } else { 1 };
        assert_eq!(
            layout.logical_bytes() - ordinary.logical_bytes(),
            pixels * (16 * samples + 16 + 4 * (samples + 1) + reactive)
        );
        let requests = super::requests::requests(layout);
        assert_eq!(requests.len(), layout.resource_count() as usize);
        assert_eq!(
            requests
                .iter()
                .map(|r| r.key.logical_bytes().unwrap())
                .sum::<u64>(),
            layout.logical_bytes()
        );
        let (budget, _) = ResourceBudget::with_initial(layout.logical_bytes(), 0);
        let mut pool = AttachmentPool::default();
        let admitted = AdmittedTargetAllocations::plan(&mut pool, &budget, layout).unwrap();
        let resolved = admitted.get(AttachmentRole::Reactive).unwrap();
        assert_eq!(resolved.key().format, wgpu::TextureFormat::R8Unorm);
        assert_eq!(resolved.lease().bytes(), pixels);
        assert_eq!(
            admitted.get(AttachmentRole::ReactiveSource).is_some(),
            samples > 1
        );
        let source = admitted
            .get(AttachmentRole::AuxiliaryPredictedDepthSource)
            .unwrap();
        let previous = admitted
            .get(AttachmentRole::AuxiliaryPredictedDepth)
            .unwrap();
        assert_ne!(source.lease().id(), previous.lease().id());
        assert_eq!(
            (source.lease().bytes(), previous.lease().bytes()),
            (4 * samples * pixels, 4 * pixels)
        );
        assert!(AdmittedTargetAllocations::plan(&mut pool, &budget, layout).is_err());
        assert_eq!(budget.used_bytes(), layout.logical_bytes());
        drop(admitted);
        assert_eq!(budget.used_bytes(), 0);
        assert!(ordinary.with_temporal_aa(true).is_err());
    }
}
