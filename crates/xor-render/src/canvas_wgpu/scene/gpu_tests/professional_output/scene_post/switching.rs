//! 不同作者文件真实Writer/Cook，复用旧tracked捕获；不复制程序编译/回读/数值核。
use super::*;
use std::fs;
use xor_asset::{ImportPipeline, MaterialDomain, MaterialPayload, MaterialProgramSource};
fn variant(p: &project::Project) -> RenderMaterialAsset {
    let suffix = if p.language == "python" {
        "xsl"
    } else {
        "wgsl"
    };
    let source = fs::read_to_string(p.root.join(format!("Assets/post.{suffix}"))).unwrap();
    let (old, new) = if p.language == "python" {
        ("2.0 if z > 0.5 else 0.5", "4.0 if z > 0.5 else 0.25")
    } else {
        ("select(0.5, 2.0, z > 0.5)", "select(0.25, 4.0, z > 0.5)")
    };
    assert_eq!(
        source.matches(old).count(),
        1,
        "只生成已知作者数值的不同来源，不改编译/链接文本"
    );
    let source = source.replacen(old, new, 1);
    let path = format!("Assets/post-b.{suffix}");
    fs::write(p.root.join(&path), &source).unwrap();
    let mut pipeline = ImportPipeline::new().with_metadata_root(&p.root).unwrap();
    pipeline.register_importer(Arc::new(xor_asset::MaterialImporter::new()));
    let b = project::cook(
        &pipeline,
        &p.root,
        "post-b",
        MaterialPayload {
            domain: MaterialDomain::PostProcess,
            program: Some(MaterialProgramSource::Module {
                path: path.clone(),
                vertex_entry: "vs".into(),
                fragment_entry: "fs".into(),
                target_naga_bits: 0,
            }),
            ..Default::default()
        },
    );
    assert_ne!(b.key, p.post.key);
    assert_ne!(
        b.program.as_ref().unwrap().digest(),
        p.post.program.as_ref().unwrap().digest()
    );
    let ready = b.program.as_ref().unwrap().post_process().unwrap();
    assert_eq!(
        ready.module().report().source_proof().external[0].project_path,
        path
    );
    p.record("switching-source-b",json!({"source":path,"sha256":project::sha(source.as_bytes()),"program_a_key":p.post.key,"program_b_key":b.key,"program_a_digest":p.post.program.as_ref().unwrap().digest(),"program_b_digest":b.program.as_ref().unwrap().digest(),"scale_a":[0.5,2.0],"scale_b":[0.25,4.0]}));
    b
}
fn select_b(renderer: &mut WgpuCanvasRenderer, p: &project::Project, b: &RenderMaterialAsset) {
    let (mut scene, _) = fixture::scene(p, true, true);
    scene.environment.post_process_material = Some(b.key.clone());
    renderer.set_scene(&scene);
}
fn output_id(renderer: &WgpuCanvasRenderer) -> u64 {
    renderer
        .scene
        .author_post
        .output_allocation()
        .unwrap()
        .lease()
        .id()
}
pub(super) fn run(context: &Arc<xor_gpu::GpuContext>, p: &project::Project) {
    let b = variant(p);
    let mut renderer = fixture::renderer(
        context,
        p,
        SceneMsaaMode::Disabled,
        TemporalAaMode::Disabled,
        false,
        false,
        true,
    );
    let baseline = capture::run(&mut renderer, context, p, "switch-base", false, 0);
    fixture::settle(&mut renderer, context);
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let surface = counter.live();
    assert!(surface > 0);
    fixture::set_post(&mut renderer, p, true, true);
    let requests = fixture::requests(&renderer, false);
    let a = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    let aid = output_id(&renderer);
    assert_eq!(counter.live(), surface + 1);
    // A实际旧命令还在host，B从新XMT/不同Module真实Cook加入同一原bank。
    let (_, mut assets) = fixture::scene(p, true, true);
    assets.materials.push(b.clone());
    renderer.set_assets(&assets);
    select_b(&mut renderer, p, &b);
    let requests = fixture::requests(&renderer, false);
    let next = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    let bid = output_id(&renderer);
    assert_ne!(
        aid, bid,
        "旧A target租约未结束，B不能覆盖同一物理allocation"
    );
    assert_eq!(
        counter.live(),
        surface + 2,
        "A旧FrameUploads与B current/encoded必须共同计入原counter"
    );
    fixture::set_post(&mut renderer, p, false, true);
    let requests = fixture::requests(&renderer, false);
    let none = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    assert!(renderer.scene.author_post.output_allocation().is_none());
    assert_eq!(counter.live(), surface + 2);
    let a_data = a.submit(context, p, "switch-held-a");
    let a_values = oracle::depth_scale(&baseline, &a_data);
    let b_data = next.submit(context, p, "switch-held-b");
    // B/A的far=.5、near=2，恰好复用已冻结的同一个独立幂二数值核。
    let b_values = oracle::depth_scale(&a_data, &b_data);
    let no_data = none.submit(context, p, "switch-none");
    oracle::equal(&baseline, &no_data);
    drop((a_data, b_data, no_data));
    fixture::settle(&mut renderer, context);
    assert_eq!(counter.live(), surface);
    // 再编码不同A/B但均不提交，丢弃current不等于丢弃两份真正旧PSO读者。
    fixture::set_post(&mut renderer, p, true, true);
    let requests = fixture::requests(&renderer, false);
    let cancelled_a = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    let cancel_a_id = output_id(&renderer);
    select_b(&mut renderer, p, &b);
    let requests = fixture::requests(&renderer, false);
    let cancelled_b = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    let cancel_b_id = output_id(&renderer);
    assert_ne!(cancel_a_id, cancel_b_id);
    assert_eq!(counter.live(), surface + 2);
    let budget = renderer.scene.target_budget.clone();
    let own_capture = cancelled_a.capture.logical_bytes() + cancelled_b.capture.logical_bytes();
    drop(renderer);
    assert_eq!(counter.live(), surface + 2);
    let live = budget.used_bytes();
    assert!(
        live >= own_capture + 16 * u64::from(fixture::EXTENT[0]) * u64::from(fixture::EXTENT[1])
    );
    cancelled_a.cancel();
    super::super::fixture::wait(context, None);
    assert_eq!(
        counter.live(),
        surface + 1,
        "取消A只退A，B及其Surface仍是真正旧读者"
    );
    assert!(budget.used_bytes() > 0);
    let after_a = budget.used_bytes();
    cancelled_b.cancel();
    super::super::fixture::wait(context, None);
    assert_eq!(counter.live(), 0);
    assert_eq!(budget.used_bytes(), 0);
    p.record("different-programs",json!({"language":p.language,"surface_pipelines":surface,"old_a_target":aid,"new_b_target":bid,"a_original_values":a_values,"b_over_a_values":b_values,"cancel_a_target":cancel_a_id,"cancel_b_target":cancel_b_id,"retained_after_renderer_drop":live,"retained_after_a_cancel":after_a,"remaining_after_a_cancel":surface+1,"after_last_cancel_programs":counter.live(),"after_last_cancel_target_bytes":budget.used_bytes(),"undrawn_atlas_border_covered":false,"normal_product_acceptance":false}));
}
