//! 时间只沿原Host输入改变Uniform，不制造材质修订或重编译PSO。
use super::*;

const SOURCE: &str = r#"
def material():
    t = time_seconds()
    return surface(emissive=vec3(0.25 + t, 0.5, 1.0), roughness=0.25 + t * 0.25)
"#;

#[test]
#[ignore = "实际GPU：ABI2 Host时间0/.25/1与不重编PSO、Storage/Attributes独立内建oracle"]
fn typed_python_gpu_context_time_uses_host_value_without_recompiling_programs() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        let (actual, mut reference, assets) = sources(SOURCE, "context-time");
        let mut renderer =
            fixture::renderer(&context, 0, SceneMsaaMode::Disabled, 96, &actual, &assets);
        let mut identity = None;
        for (step, time) in [0.0, 0.25, 1.0].into_iter().enumerate() {
            renderer.set_simulation_time_seconds(time).unwrap();
            let label = format!("typed-python-context-time-attributes{attributes}-step{step}");
            let observed =
                fixture::draw(&mut renderer, &context, &actual, &format!("{label}-actual"));
            reference.objects[0].material.inline_surface.emissive_color =
                [0.25 + time as f32, 0.5, 1.0];
            reference.objects[0].material.inline_surface.roughness = 0.25 + time as f32 * 0.25;
            let expected = fixture::reference(
                &context,
                &reference,
                &assets,
                SceneMsaaMode::Disabled,
                &format!("{label}-builtin"),
            );
            capture::equal_surface(&observed, &expected);
            support::visible(&observed, 1);
            let now = (
                fixture::digest(&renderer),
                renderer.scene.pipelines.author_programs.counter.live(),
            );
            if let Some(first) = identity {
                assert_eq!(now, first, "时间Uniform变化不得重建作者目录/PSO");
                assert_eq!(
                    renderer
                        .diagnostics()
                        .scene_programs
                        .frame_created_pipelines,
                    0
                );
            } else {
                identity = Some(now);
            }
            fact(
                &format!("{label}-facts"),
                serde_json::json!({"time_seconds":time,"attributes":attributes,"program_identity":now.0,"live_author_pipelines":now.1,"diagnostics":renderer.diagnostics()}),
            );
        }
    }
}
