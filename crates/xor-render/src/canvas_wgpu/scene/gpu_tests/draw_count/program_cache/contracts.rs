//! 合同必须由整批冻结后的Release程序运行；不把未执行源码算作证据。
use super::*;

#[test]
#[ignore = "真实GPU：同Context三PSO共享/独立七Buffer/取消退款及actual-cap 32帧ABBA成本"]
fn gpu_draw_count_program_cache_reuses_pipelines_and_keeps_versions_independent() {
    let context = f::context();
    let (scene, assets) = data::scene();
    f::json(
        "e60-context",
        serde_json::json!({"schema":"XOR_COUNT_PROGRAM_CACHE_CONTEXT_V1",
        "adapter":format!("{:?}",context.adapter().get_info()),
        "actual_features":format!("{:?}",context.device().features()),
        "actual_limits":format!("{:?}",context.device().limits()),
        "actual_count_support":format!("{:?}",context.indexed_indirect_count_support()),
        "release_requested":true,"debug_assertions":cfg!(debug_assertions),
        "claim":"程序创建调用不是驱动编译次数；逻辑容量不是物理VRAM；不推导FPS"}),
    );
    if cfg!(debug_assertions) {
        panic!("有限成本必须来自Release合同程序");
    }
    if context
        .indexed_indirect_count_support()
        .max_count()
        .is_none()
    {
        gates::fixed_fallback(&context, &scene, &assets);
        return;
    }
    // 第二闭合工厂只用于来源拒绝；不能用同Device局部ID冒充实际Context身份。
    let other = f::context();
    for lod in [false, true] {
        lifecycle::verify(&context, &other, &scene, &assets, lod);
    }
    performance::verify(&context, &scene, &assets);
}
