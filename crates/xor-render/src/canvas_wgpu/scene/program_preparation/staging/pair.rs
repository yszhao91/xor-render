//! 必需表面与可选材质族只借用同一套已发布布局。两个候选全部成功后才交回原事务。
use super::super::required_programs::{RequiredProgramStage, RequiredPrograms};
use crate::canvas_wgpu::{
    scene::pipeline::{main_layers::MainLayerStage, MainLayerCandidate, ScenePipelines},
    CanvasRenderError,
};

/// 只在两批都有真实缺槽时工作。线程启动失败时仍由当前线程完成原有创建。
pub(super) fn prepare(
    device: &wgpu::Device,
    scene: &ScenePipelines,
    required: &mut RequiredProgramStage,
    main: Option<MainLayerStage>,
) -> Result<(RequiredPrograms, Option<MainLayerCandidate>), CanvasRenderError> {
    let inputs = super::super::required_programs::RequiredInputs::from(scene);
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    let mut main = main;
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    if main.is_some()
        && !required.is_empty()
        && !(cfg!(debug_assertions) && std::env::var_os("XOR_RENDER_SERIAL_FACTORY").is_some())
        && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 4)
    {
        let result = std::thread::scope(|scope| {
            let worker = std::thread::Builder::new()
                .name("xor-required-pso".into())
                .spawn_scoped(scope, || {
                    // wgpu 29 原生错误域按线程隔离。不能依赖调用方的错误域捕获子线程错误。
                    pollster::block_on(super::super::checked_async(
                        device,
                        "scene parallel required surface",
                        || required.prepare(device, &inputs),
                    ))
                })
                .ok()?;
            let optional = main.take().expect("已确认材质候选").prepare(device, scene);
            let mandatory = worker
                .join()
                .unwrap_or_else(|p| std::panic::resume_unwind(p));
            Some(mandatory.map(|m| (m, Some(optional))))
        });
        if let Some(output) = result {
            return output;
        }
    }
    Ok((
        required.prepare(device, &inputs),
        main.map(|s| s.prepare(device, scene)),
    ))
}
