use super::*;

#[test]
#[ignore = "真实GPU：有界作者DAG的Storage/Attributes/Visible/HISM/LOD/Count主图与粗糙度附件"]
fn e90_author_graph_actual_surfaces_match_builtin_author_reference() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        for route in 0..=if attributes { 0 } else { 3 } {
            let samples = if route == 2 {
                SceneMsaaMode::Msaa4x
            } else {
                SceneMsaaMode::Disabled
            };
            let (actual, reference, assets) = fixture::sources(0.25, [2., 1., 0.5]);
            let mut renderer = fixture::renderer(&context, route, samples, 64, &actual, &assets);
            let label = format!(
                "e90-values-attributes{attributes}-route{route}-samples{}",
                samples.sample_count()
            );
            let observed =
                fixture::draw(&mut renderer, &context, &actual, &format!("{label}-graph"));
            let expected = fixture::reference(
                &context,
                &reference,
                &assets,
                samples,
                &format!("{label}-builtin"),
            );
            fact(
                &label,
                serde_json::json!({"scope":"实际Shader/表面语义；非性能/完整材质品质", "attributes":attributes,"route":route,"samples":samples.sample_count(),"diagnostics":renderer.diagnostics(),"graph_digest":fixture::digest(&renderer),"live_author_pipelines":renderer.scene.pipelines.author_programs.counter.live()}),
            );
            capture::equal_surface(&observed, &expected);
            assert!(observed.raw[2]
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| u32::from_le_bytes(*p) != 0));
            assert!(fixture::digest(&renderer).is_some());
            assert!(renderer.scene.pipelines.author_programs.counter.live() > 0);
            if route > 0 {
                assert!(
                    renderer.diagnostics().work.indirect_indexed_draw_calls > 0
                        || renderer
                            .diagnostics()
                            .work
                            .multi_draw_indexed_indirect_count_calls
                            > 0
                );
            }
            if route == 2 && renderer.diagnostics().capabilities.gpu_multi_draw_count {
                assert!(
                    renderer
                        .diagnostics()
                        .work
                        .multi_draw_indexed_indirect_count_calls
                        > 0,
                    "两个真实兼容bin必须消费Count程序"
                );
            }
            if route == 3 {
                assert!(renderer.scene.lod_active_views[0]);
            }
        }
        sampling::run(&context, attributes);
    }
}
