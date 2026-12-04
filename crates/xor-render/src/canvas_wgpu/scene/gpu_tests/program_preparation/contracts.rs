//! 每个实际API仅一个新合同，有限两种CSM需求，不反复旧成功基线或成本矩阵。
use super::*;

#[test]
#[ignore = "真实GPU：固定程序Scope前准备、验证失败原子、CSM caster缓存/COW/取消/最终退款"]
fn gpu_program_preparation_is_atomic_and_reuses_actual_caster_programs() {
    let ctx = super::super::draw_count::fixture::context();
    let (source, assets) = fixture::input();
    for mode in [
        DirectionalShadowMode::Cascades2,
        DirectionalShadowMode::Cascades4,
    ] {
        let label = format!("e61-k{}", mode.cascade_count());
        let config = fixture::config(mode);
        atomic::zero_budget(&ctx, &source, &assets, config, &format!("{label}-budget"));
        let opaque = fixture::opaque(&source);
        let mut renderer = fixture::renderer(&ctx, &opaque, &assets, config, false);
        programs::Programs::capture(&renderer).empty();
        let frame = renderer.diagnostics().frame_index;
        fixture::no_render(&mut renderer, &ctx);
        assert_eq!(renderer.diagnostics().frame_index, frame);
        assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
        programs::Programs::capture(&renderer).empty();
        let old_image = f::draw(&mut renderer, &ctx, &f::requests(&opaque));
        atomic::failed_future(
            &mut renderer,
            &ctx,
            &source,
            &old_image,
            &format!("{label}-actual-validation-failure"),
        );
        let (cold, cold_cpu_ns) = evidence::draw_timed(&mut renderer, &ctx, &source);
        let fixed = evidence::reference(
            &ctx,
            &source,
            &assets,
            config,
            (&renderer, &cold),
            &format!("{label}-cold"),
            true,
        );
        let program = programs::Programs::actual(&renderer, &ctx);
        program.save(&format!("{label}-actual-programs"));
        let seven = owners::Casters::new(&renderer);
        fixture::settle(&mut renderer, &ctx);
        let (warm, warm_cpu_ns) = evidence::draw_timed(&mut renderer, &ctx, &source);
        // 暖帧无需重复原件；同真实场景RGBA/HDR仍必须严格相等。
        assert_eq!(warm.output, cold.output);
        assert_eq!(warm.hdr, cold.hdr);
        program.same(&renderer);
        seven.same(&renderer);
        f::json(
            &format!("{label}-cold-warm"),
            serde_json::json!({"cold_encode_cpu_ns":cold_cpu_ns,"warm_encode_cpu_ns":warm_cpu_ns,
            "frame_index":renderer.diagnostics().frame_index,"diagnostics":renderer.diagnostics(),
            "timing":"包含fixture宿主附件、HDR probe的encode墙钟；不含submit/wait，不声称PSO纯编译成本/FPS"}),
        );
        drop(seven);
        drop(program);
        lifecycle::verify(renderer, &ctx, &source, &assets, config, fixed, &label);
    }
}
