//! 真Skin/Wind几何上的两种作者程序；沿原捕获提交，完整主图与附件对照内建材质。
use super::*;
use crate::{
    canvas_wgpu::scene::gpu_tests::skinning::fixture as skin, production::RenderMaterialSurface,
};

fn program_pair() -> [(&'static str, Arc<xor_asset::CompiledMaterialProgram>); 2] {
    let color = programs::color(2);
    let roughness = programs::roughness(2);
    let python = support::compiled(&format!(
        "def material():\n    return surface(emissive=vec3({:?},{:?},{:?}),roughness={roughness:?})\n",
        color[0], color[1], color[2]
    ));
    let native = programs::compile(2, false).value;
    assert!(native.as_wgsl().is_some());
    [("python", python), ("native", native)]
}
fn surface(final_values: bool) -> RenderMaterialSurface {
    RenderMaterialSurface {
        base_color: [0.0, 0.0, 0.0, 1.0],
        roughness: if final_values {
            programs::roughness(2)
        } else {
            0.125
        },
        emissive_color: if final_values {
            programs::color(2)
        } else {
            [0.0; 3]
        },
        emissive_strength: 1.0,
        unlit: false,
        ..Default::default()
    }
}
fn ownership(renderer: &WgpuCanvasRenderer, digest: [u8; 32], scope: u8) -> serde_json::Value {
    let owners = measure::owners(renderer);
    assert!(owners
        .iter()
        .any(|v| v.domain < 3 && v.selected == [digest]));
    assert!(owners
        .iter()
        .any(|v| v.domain == scope && v.selected == [digest]));
    serde_json::json!(owners
        .iter()
        .map(|v| serde_json::json!({
            "domain":v.domain,"family":v.family,"raster":v.raster,"role":v.role,
            "programs":v.selected,"pipelines":v.pipelines
        }))
        .collect::<Vec<_>>())
}

#[test]
#[ignore = "实际GPU：Python/Native常量作者进入真实八影响Skin Main/AOV，与同姿态内建材质全图对照"]
fn surface_ir_python_and_native_reach_actual_dynamic_skin_main_and_aov() {
    let context = base::context(false);
    for (language, program) in program_pair() {
        let (mut scene, mut assets) = skin::scene(false);
        scene.environment.mode = EnvironmentMode::Disabled;
        scene.lights.clear();
        let mut reference = scene.clone();
        let key = "surface-ir-dynamic";
        assets.materials.push(support::material(
            key,
            surface(false),
            Default::default(),
            program.clone(),
        ));
        for object in &mut scene.objects {
            support::bind(object, key);
        }
        for object in &mut reference.objects {
            object.material = Default::default();
            object.material.use_inline = true;
            object.material.inline_surface = surface(true);
        }
        let requests = skin::requests(&scene);
        let mut actual = skin::renderer(&context, &scene, &assets, SceneMsaaMode::Disabled, 0);
        let mut builtin = skin::renderer(&context, &reference, &assets, SceneMsaaMode::Disabled, 0);
        let prefix = format!("surface-ir-dynamic-{language}");
        let first = capture::submit(
            capture::encode(&mut actual, &context, &requests).unwrap(),
            &context,
            &format!("{prefix}-bind-actual"),
        );
        let expected = capture::submit(
            capture::encode(&mut builtin, &context, &requests).unwrap(),
            &context,
            &format!("{prefix}-bind-builtin"),
        );
        capture::equal_surface(&first, &expected);
        assert_eq!(first.raw[3], expected.raw[3]);
        skin::pose(&mut actual, &assets, 1, [0.125, 0.0], false);
        skin::pose(&mut builtin, &assets, 1, [0.125, 0.0], false);
        let moved = capture::submit(
            capture::encode(&mut actual, &context, &requests).unwrap(),
            &context,
            &format!("{prefix}-moved-actual"),
        );
        let expected = capture::submit(
            capture::encode(&mut builtin, &context, &requests).unwrap(),
            &context,
            &format!("{prefix}-moved-builtin"),
        );
        capture::equal_surface(&moved, &expected);
        assert_eq!(moved.raw[3], expected.raw[3]);
        assert_ne!(first.raw[2], moved.raw[2], "真实姿态必须改变动态对象覆盖");
        assert!(actual.scene.test_skin_snapshot().unwrap().ready());
        let dispatches = actual
            .diagnostics()
            .cpu_pass_timings
            .iter()
            .find(|v| v.pass == crate::production::ProductionPass::Skinning)
            .unwrap()
            .work
            .compute_dispatches;
        assert!(dispatches > 0, "不能用静态几何或动态标记替代原Skin Compute");
        let covered = (0..64 * 32)
            .filter(|&i| {
                let id = moved.id(i);
                if id == 0 || moved.lookup[id as usize] != "animated" {
                    return false;
                }
                assert_eq!(moved.motion(i), [0.03125, 0.0, 1.0, 1.0]);
                true
            })
            .count();
        assert!(covered > 32);
        let owners = ownership(&actual, program.digest(), 4);
        fact(
            &format!("{prefix}-facts"),
            serde_json::json!({
                "language":language,"program":program.digest(),"geometry":"original-eight-influence-skin",
                "skin_dispatches":dispatches,"dynamic_covered_pixels":covered,"pose_translation":[0.125,0.0],
                "expected_emissive":programs::color(2),"expected_roughness":programs::roughness(2),
                "actual_submission":moved.submission,"reference_submission":expected.submission,
                "actual_artifact":format!("{prefix}-moved-actual.motion"),
                "reference_artifact":format!("{prefix}-moved-builtin.motion"),
                "owners":owners,"diagnostics":actual.diagnostics(),
                "scope":"真实动态材质消费者；同姿态内建表面参考，非新增动画算法验收/性能测量"
            }),
        );
    }
}

#[test]
#[ignore = "实际GPU：Native作者进入原capacity真实Wind Main/AOV，Storage/Attributes全图内建对照"]
fn surface_ir_native_reaches_actual_wind_main_and_aov() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        let mut f = fixture::input(8, false);
        let program = programs::compile(2, false).value;
        let object = f.actual.objects[7].clone();
        let mut reference = f.reference.objects[7].clone();
        assert!(object.wind.as_ref().is_some_and(|v| v.enabled));
        reference.material.inline_surface = surface(true);
        f.actual.objects = vec![object];
        f.reference.objects = vec![reference];
        f.actual.terrain_bindings.clear();
        f.reference.terrain_bindings.clear();
        f.assets.materials[7].surface = surface(false);
        f.assets.materials[7].program = Some(xor_asset::ReadyMaterialProgram::from_surface(
            program.clone(),
        ));
        let mut actual = fixture::renderer(&context, &f);
        let mut builtin = fixture::renderer(&context, &f);
        builtin.set_scene(&f.reference);
        actual.set_simulation_time_seconds(0.0).unwrap();
        builtin.set_simulation_time_seconds(0.0).unwrap();
        let prefix = format!("surface-ir-native-wind-attributes{attributes}");
        let first = capture::submit(
            life_support::pending(&mut actual, &context, &f.actual, true),
            &context,
            &format!("{prefix}-zero-actual"),
        );
        let expected = capture::submit(
            life_support::pending(&mut builtin, &context, &f.reference, true),
            &context,
            &format!("{prefix}-zero-builtin"),
        );
        capture::equal_surface(&first, &expected);
        actual.set_simulation_time_seconds(0.25).unwrap();
        builtin.set_simulation_time_seconds(0.25).unwrap();
        let moved = capture::submit(
            life_support::pending(&mut actual, &context, &f.actual, true),
            &context,
            &format!("{prefix}-quarter-actual"),
        );
        let expected = capture::submit(
            life_support::pending(&mut builtin, &context, &f.reference, true),
            &context,
            &format!("{prefix}-quarter-builtin"),
        );
        capture::equal_surface(&moved, &expected);
        assert_ne!(first.raw[2], moved.raw[2], "真实风位移必须改变几何覆盖");
        support::visible(&moved, 1);
        let owners = ownership(&actual, program.digest(), 5);
        fact(
            &format!("{prefix}-facts"),
            serde_json::json!({
                "language":"native","attributes":attributes,"program":program.digest(),
                "geometry":"capacity-object-7-original-wind","time_seconds":[0.0,0.25],
                "expected_emissive":programs::color(2),"expected_roughness":programs::roughness(2),
                "actual_submission":moved.submission,"reference_submission":expected.submission,
                "actual_artifact":format!("{prefix}-quarter-actual.motion"),
                "reference_artifact":format!("{prefix}-quarter-builtin.motion"),
                "owners":owners,"diagnostics":actual.diagnostics(),
                "scope":"Native实际Wind材质消费者；原PythonWind/default128门保持独立"
            }),
        );
    }
}
