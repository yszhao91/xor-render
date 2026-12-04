//! Canvas 资源验证与帧目标错误合同。

/// Canvas 渲染失败原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasRenderError {
    /// 显式原生图元遇到尚未实现的组合；不静默换Surface或降低作者请求。
    UnsupportedNativePrimitive {
        feature: &'static str,
    },
    /// Host模拟秒非有限、为负或溢出GPU f32；保留上一输入，不生成自己的时间。
    InvalidSimulationTime,
    /// 同原单slotCPU候选尚未完成，宿主维持准备态，不能当渲染错误。
    ScenePreparationPending,
    /// 原后台任务收到取消；不发布候选。
    SceneCpuPreparationCancelled,
    /// 设备、来源或几何兼容资格失效；旧成功场景保留。
    SceneCpuPreparationInvalid {
        reason: &'static str,
    },
    /// 原粒子作者/设备/预算纯预检失败，旧提交state不变。
    InvalidParticleEmitter {
        emitter_id: String,
        reason: String,
    },
    /// 作者静态光照来源或其有界成员目录未通过准入。
    InvalidLightmap {
        reason: String,
    },
    /// 空间维护休眠预设也必须严格拒绝。
    InvalidSpatialMaintenance {
        reason: String,
    },
    /// 真实共享Context已失效；由原App新设备/权威资产重建，不能借SurfaceLost恢复。
    GpuDeviceLost(xor_gpu::GpuDeviceLostInfo),
    /// 固定惰性程序候选在创建Shader/PSO前超出额度；保留原有效程序。
    SceneProgramBudgetExceeded {
        prepared_pipelines: u32,
        requested_pipelines: u32,
        max_pipelines: u32,
    },
    /// 内置程序候选编译失败；场景及旧程序未发布，保留实际wgpu错误上下文。
    ProgramPreparationFailed {
        stage: &'static str,
        reason: String,
    },
    /// 几何高光预设无论是否启用均在资源创建前严格验证。
    InvalidSpecularAa {
        field: &'static str,
        reason: &'static str,
    },
    /// 作者级联预设在任何模式下都严格验证，不能在创建PSO后才降级。
    InvalidShadowCascades {
        field: &'static str,
        reason: &'static str,
    },
    /// 显式级联实际布局超限；不静默减少层数或改用Single。
    UnsupportedShadowCascades {
        limit: &'static str,
        required: u64,
        available: u64,
    },
    FormatMismatch,
    SampleCountMismatch,
    /// scoped渲染器只能接收真实工厂域；在任何CPU/GPU变更前拒绝误配。
    GpuContextRequired,
    GpuContextMismatch,
    /// 运动输出要求同Context工厂帧；裸encoder无法证明真正上一提交帧。
    TrackedGpuFrameRequired,
    /// 同一共同帧的参与者注册失败；宿主须丢弃整个候选帧。
    GpuFrameRegistrationFailed {
        reason: String,
    },
    /// 实际请求设备不足以运行运动生产链，不能伪造零速度或静默缩限额。
    UnsupportedMotionVectors {
        limit: &'static str,
        required: u64,
        available: u64,
    },
    UnsupportedCanvasOutput {
        reason: &'static str,
    },
    /// 独立视图在创建附件或发布CPU状态之前完成身份、相机与布局验证。
    InvalidCanvasView {
        view_id: String,
        reason: &'static str,
    },
    /// 保留源精度准入的具体错误，不把超预算静默当成一般相机失败。
    InvalidWorldCoordinates {
        reason: String,
    },
    UnsupportedSceneMsaa {
        reason: &'static str,
    },
    /// 当前实例路线的实际顶点布局不获Device授权，创建PSO前返回。
    UnsupportedSceneVertexLayout {
        limit: &'static str,
        required: u64,
        available: u64,
    },
    /// 有实际视口消费的附件尺寸必须为正且不超过获准Device的D2限制。
    InvalidFrameTargetExtent {
        width: u32,
        height: u32,
        shadow_resolution: u32,
        max_dimension: u32,
    },
    /// 附件逻辑字节计算溢出；不得绕过准入后尝试创建GPU纹理。
    FrameTargetCapacityOverflow,
    /// 常驻材质Texture完整mip容量溢出；准入前拒绝，不创建GPU资源。
    TextureResourceCapacityOverflow,
    /// 合法源纹理无法满足显式质量请求；联合准入前拒绝，不能偷偷改变最高mip。
    InvalidTextureResidency {
        texture_key: String,
        reason: &'static str,
    },
    /// 编码政策前提或已提供派生链损坏；不得作为Prefer成功回退吞掉。
    InvalidTextureEncoding {
        texture_key: String,
        reason: String,
    },
    /// 显式mip来源损坏或实际采样槽不匹配；冷事务拒绝，不能伪装旧checker。
    InvalidTextureMipProvenance {
        texture_key: String,
        reason: String,
    },
    /// 显式HDR时域AA超出实际Device限制，在任何帧资源或GPU程序创建前拒绝。
    UnsupportedTemporalAa {
        limit: &'static str,
        required: u64,
        available: u64,
    },
    /// 新材质采样绑定不满足实际Device限制，PSO创建前拒绝。
    UnsupportedMaterialSampling {
        limit: &'static str,
        required: u64,
        available: u64,
    },
    /// 权威恢复命名域耗尽；在实际场景资源提交前结构化拒绝，不能回绕复用身份。
    SceneIdentityScopeExhausted,
    /// 成功完整场景目录版本耗尽；在scope/上传/业务提交之前拒绝，不复用旧身份。
    SceneOcclusionRevisionExhausted,
    /// M1描述或布局不满足纯计划合同；不是遮挡查询结果。
    InvalidSceneOcclusion {
        reason: &'static str,
    },
    OcclusionResourceCapacityOverflow,
    /// 环境输入错误在发布或纯计划阶段拒绝，保持旧有效GPU状态。
    InvalidEnvironment {
        reason: &'static str,
    },
    MissingEnvironmentAsset {
        namespace: String,
        key: String,
    },
    EnvironmentIdentityCollision,
    UnsupportedGpuEnvironment {
        reason: &'static str,
    },
    EnvironmentCapacityOverflow,
    EnvironmentWorkBudgetExceeded {
        required: u64,
        max: u64,
    },
    /// 暂存池已被未提交/未完成帧占用；调用方提交/轮询后重试，不阻塞等待 GPU。
    UploadBudgetExceeded {
        requested_bytes: u64,
        reserved_bytes: u64,
        max_bytes: u64,
    },
    UploadPollingFailed(String),
    /// 编码/在途帧数达到上限；提交、完成或丢弃后重试，避免依赖日志无限增长。
    UploadFrameLimitExceeded {
        max_frames: u32,
    },
    /// 逻辑资源域的所有存活版本超过预算；不等同驱动分配量或实际 VRAM 驻留。
    GpuResourceBudgetExceeded {
        resource: &'static str,
        requested_bytes: u64,
        reserved_bytes: u64,
        max_bytes: u64,
    },
    /// 材质数值无效；全部预检完成前不得修改 GPU 表。
    InvalidSceneMaterial {
        reason: &'static str,
    },
    /// 灯参数、设备能力或共同容量不满足合同；拒绝静默截断和非有限上传。
    InvalidSceneLight {
        reason: &'static str,
    },
    /// 场景对象身份或变换无效，拒绝上传非有限矩阵或奇异法线矩阵。
    InvalidSceneInstance {
        object_id: String,
        reason: &'static str,
    },
    SceneBufferCapacityExceeded {
        resource: &'static str,
        required_bytes: u64,
        max_bytes: u64,
    },
}

mod display;
