//! 追加而非改号：历史序列化身份和独立LOD父阶段都是外部诊断合同。
use super::*;

#[test]
fn old_timing_and_pass_ordinals_are_preserved_and_lod_is_appended() {
    for (ordinal, pass) in [
        ProductionPass::EnvironmentCook,
        ProductionPass::GpuVisibility,
        ProductionPass::LocalLightTiles,
        ProductionPass::ShadowMap,
        ProductionPass::HdrForward,
        ProductionPass::BloomExtract,
        ProductionPass::BloomBlurHorizontal,
        ProductionPass::BloomBlurVertical,
        ProductionPass::Tonemap,
        ProductionPass::SeedSelection,
        ProductionPass::OccluderDepth,
        ProductionPass::HzbBuild,
        ProductionPass::GpuMeshLod,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(pass as usize, ordinal);
    }
    for (ordinal, phase) in [
        GpuKernelPhase::ClearSpatialFlags,
        GpuKernelPhase::TraverseHierarchy,
        GpuKernelPhase::ScanFlags,
        GpuKernelPhase::CullScan,
        GpuKernelPhase::ScanLevels,
        GpuKernelPhase::ScatterVisible,
        GpuKernelPhase::WriteArguments,
        GpuKernelPhase::EnvironmentConvert,
        GpuKernelPhase::EnvironmentMips,
        GpuKernelPhase::EnvironmentProjection,
        GpuKernelPhase::EnvironmentDiffuse,
        GpuKernelPhase::EnvironmentPrefilter,
        GpuKernelPhase::EnvironmentDfg,
        GpuKernelPhase::OcclusionSeedSelection,
        GpuKernelPhase::OcclusionDepth,
        GpuKernelPhase::OcclusionPyramid,
        GpuKernelPhase::MeshLodSelect,
        GpuKernelPhase::MeshLodCountScan,
        GpuKernelPhase::MeshLodScanLevels,
        GpuKernelPhase::MeshLodScatterVisible,
        GpuKernelPhase::MeshLodWriteArguments,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(phase as usize, ordinal);
    }
}

#[cfg(feature = "wgpu-backend")]
#[test]
fn lod_kernels_have_a_distinct_parent_without_renaming_old_visibility() {
    for phase in [
        GpuKernelPhase::MeshLodSelect,
        GpuKernelPhase::MeshLodCountScan,
        GpuKernelPhase::MeshLodScanLevels,
        GpuKernelPhase::MeshLodScatterVisible,
        GpuKernelPhase::MeshLodWriteArguments,
    ] {
        assert_eq!(phase.parent_pass(), ProductionPass::GpuMeshLod);
        let json = serde_json::to_string(&phase).unwrap();
        assert_eq!(
            serde_json::from_str::<GpuKernelPhase>(&json).unwrap(),
            phase
        );
    }
    assert_eq!(
        GpuKernelPhase::CullScan.parent_pass(),
        ProductionPass::GpuVisibility
    );
    assert_eq!(
        GpuKernelPhase::EnvironmentDfg.parent_pass(),
        ProductionPass::EnvironmentCook
    );
    assert!(!super::super::RendererCapabilities::default().gpu_mesh_lod);
}
