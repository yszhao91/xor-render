//! 旧入口固定Disabled；新入口只接受已准入producer的真实状态。
use super::{
    compilation, CompiledProductionGraph, EnvironmentBatchGraphPlan, EnvironmentBatchScope,
    EnvironmentGraphState, MeshLodGraphState, OcclusionGraphState, ProductionGraphError,
    ProductionPass, ProductionRendererConfig,
};

impl CompiledProductionGraph {
    pub fn compile(config: ProductionRendererConfig) -> Result<Self, ProductionGraphError> {
        Self::compile_with_environment(config, EnvironmentGraphState::Legacy)
    }

    /// 按已经准入的环境版本声明实际Compute和Fragment依赖。
    pub fn compile_with_environment(
        config: ProductionRendererConfig,
        environment: EnvironmentGraphState,
    ) -> Result<Self, ProductionGraphError> {
        Self::compile_with_environment_and_occlusion(
            config,
            environment,
            OcclusionGraphState::Disabled,
        )
    }

    /// 环境与M1状态均由本帧实际提交资源给出；config能力不生成虚假producer。
    pub fn compile_with_environment_and_occlusion(
        config: ProductionRendererConfig,
        environment: EnvironmentGraphState,
        occlusion: OcclusionGraphState,
    ) -> Result<Self, ProductionGraphError> {
        Self::compile_with_environment_and_occlusion_and_lod(
            config,
            environment,
            occlusion,
            MeshLodGraphState::Disabled,
        )
    }

    /// 两种producer均来自已准入的实际状态；LOD输出只进入主图，阴影仍base。
    pub fn compile_with_environment_and_occlusion_and_lod(
        config: ProductionRendererConfig,
        environment: EnvironmentGraphState,
        occlusion: OcclusionGraphState,
        mesh_lod: MeshLodGraphState,
    ) -> Result<Self, ProductionGraphError> {
        compilation::compile(config, environment, occlusion, mesh_lod)
    }

    pub fn environment_state(&self) -> EnvironmentGraphState {
        self.environment
    }

    /// 从已经完成全域准入的真实批次建立访问合同。
    pub fn compile_with_environment_batch(
        config: ProductionRendererConfig,
        plan: EnvironmentBatchGraphPlan,
    ) -> Result<Self, ProductionGraphError> {
        Self::compile_with_environment_batch_and_occlusion(
            config,
            plan,
            OcclusionGraphState::Disabled,
        )
    }

    /// 保持原批次validate与状态推导；M1独立输出不进入当前HDR输入。
    pub fn compile_with_environment_batch_and_occlusion(
        config: ProductionRendererConfig,
        plan: EnvironmentBatchGraphPlan,
        occlusion: OcclusionGraphState,
    ) -> Result<Self, ProductionGraphError> {
        Self::compile_with_environment_batch_and_occlusion_and_lod(
            config,
            plan,
            occlusion,
            MeshLodGraphState::Disabled,
        )
    }

    /// 继承原ENV批次validate与真实active/candidate访问；不改源Copy归属。
    pub fn compile_with_environment_batch_and_occlusion_and_lod(
        config: ProductionRendererConfig,
        plan: EnvironmentBatchGraphPlan,
        occlusion: OcclusionGraphState,
        mesh_lod: MeshLodGraphState,
    ) -> Result<Self, ProductionGraphError> {
        plan.validate()?;
        let state = EnvironmentGraphState::Bounded {
            active_version_id: plan.active_version_id,
            candidate_generation: plan.candidate_generation,
            batch_id: plan.batch_id,
            cook_required: plan.scope == EnvironmentBatchScope::Cook,
        };
        compilation::compile_batch(config, state, Some(plan), occlusion, mesh_lod)
    }

    pub fn environment_batch(&self) -> Option<&EnvironmentBatchGraphPlan> {
        self.environment_batch.as_ref()
    }

    /// 用于后端图缓存身份；NoRender/未准入状态必须是Disabled。
    pub fn occlusion_state(&self) -> OcclusionGraphState {
        self.occlusion
    }

    /// 缓存必须同时比较此状态；NoRender与未实际启用LOD时为Disabled。
    pub fn mesh_lod_state(&self) -> MeshLodGraphState {
        self.mesh_lod
    }

    pub fn passes(&self) -> &[ProductionPass] {
        &self.passes
    }
}
