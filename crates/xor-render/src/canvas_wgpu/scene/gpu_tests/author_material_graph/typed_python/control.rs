//! 动态循环、整数分支、结构/数组/矩阵的独立内建oracle及真实Owner换代。
use super::*;

const SOURCE: &str = r#"
class Record:
    value: float
    index: int

def identity(v: vec2) -> vec2:
    return mat2(1.0) * v

def accumulate(count: int) -> float:
    values: array[float, 4] = [0.5, 0.5, 0.25, 0.0]
    gain = 0.0
    for index in range(count):
        item = Record(values[index], index)
        if item.index % 2 == 0 and item.value > 0.0:
            gain += item.value
        else:
            gain += item.value * 2.0
    return gain

def material():
    count = min(int(max(param("roughness") * 8.0, 0.0)), 4)
    gain = accumulate(count)
    color = param("emissive_color")
    color = vec3(identity(color.xy), color.z) * gain * param("emissive_strength")
    return surface(emissive=color, roughness=param("roughness") * 2.0)
"#;

#[test]
#[ignore = "实际GPU：Python typed控制流独立oracle及原PSO最后Owner退款"]
fn typed_python_gpu_control_matches_builtin_and_retires_original_owners() {
    let context = base::context(false);
    let (mut actual, mut reference, mut assets) = fixture::sources(0.25, [2.0, 1.0, 0.5]);
    actual.objects.truncate(2);
    reference.objects.truncate(2);
    let program = support::compiled(SOURCE);
    assert!(program.as_wgsl().unwrap().reflection().has_loops);
    for (index, (a, b)) in actual
        .objects
        .iter_mut()
        .zip(&mut reference.objects)
        .enumerate()
    {
        let roughness = [0.25, 0.125][index];
        let gain = [1.5, 0.5][index]; // 独立手算：偶项原值、奇项两倍，不调用Python或WGSL evaluator。
        a.position = [if index == 0 { -0.85 } else { 0.85 }, 0.0, 0.0];
        a.scale = [0.55, 0.65, 1.0];
        let surface = crate::production::RenderMaterialSurface {
            roughness,
            emissive_color: [2.0, 1.0, 0.5],
            emissive_strength: 1.0,
            ..Default::default()
        };
        let key = format!("typed-control-{index}");
        assets.materials.push(support::material(
            &key,
            surface.clone(),
            Default::default(),
            program.clone(),
        ));
        support::bind(a, &key);
        b.position = a.position;
        b.scale = a.scale;
        b.material.inline_graph = None;
        b.material.inline_textures = Default::default();
        b.material.inline_surface = surface;
        b.material.inline_surface.roughness = roughness * 2.0;
        b.material.inline_surface.emissive_color = [2.0 * gain, gain, 0.5 * gain];
    }
    let samples = SceneMsaaMode::Disabled;
    let mut renderer = fixture::renderer(&context, 0, samples, 64, &actual, &assets);
    let first = fixture::draw(
        &mut renderer,
        &context,
        &actual,
        "typed-python-control-first",
    );
    let expected = fixture::reference(
        &context,
        &reference,
        &assets,
        samples,
        "typed-python-control-builtin",
    );
    capture::equal_surface(&first, &expected);
    support::visible(&first, 2);
    assert_eq!(
        renderer
            .scene
            .mesh
            .author_programs
            .as_ref()
            .map(|p| &p.directory)
            .unwrap()
            .programs()
            .len(),
        1
    );
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let live = counter.live();
    assert!(live > 0);
    let owners = renderer.scene.pipelines.author_programs.test_owners();
    let weak = Arc::downgrade(&owners[0]);
    drop(owners);
    let old = capture::encode(&mut renderer, &context, &fixture::requests(&actual)).unwrap();
    let next = support::compiled(&SOURCE.replace(
        "gain * param(\"emissive_strength\")",
        "gain * param(\"emissive_strength\") * 0.5",
    ));
    for material in &mut assets.materials {
        material.program = Some(xor_asset::ReadyMaterialProgram::from_surface(next.clone()));
        material.revision += 1;
    }
    renderer.set_assets(&assets);
    renderer.set_scene(&actual);
    let updated = capture::encode(&mut renderer, &context, &fixture::requests(&actual)).unwrap();
    assert!(weak.upgrade().is_some());
    assert_eq!(
        counter.live(),
        live * 2,
        "新旧真实Main/Surface程序同时占额度"
    );
    capture::equal_surface(
        &capture::submit(old, &context, "typed-python-control-old-reader"),
        &first,
    );
    let changed = capture::submit(updated, &context, "typed-python-control-updated");
    for object in &mut reference.objects {
        for channel in &mut object.material.inline_surface.emissive_color {
            *channel *= 0.5;
        }
    }
    let expected = fixture::reference(
        &context,
        &reference,
        &assets,
        samples,
        "typed-python-control-updated-builtin",
    );
    capture::equal_surface(&changed, &expected);
    fixture::draw(
        &mut renderer,
        &context,
        &actual,
        "typed-python-control-retirement",
    );
    assert!(weak.upgrade().is_none());
    assert_eq!(counter.live(), live);
    let pending = capture::encode(&mut renderer, &context, &fixture::requests(&actual)).unwrap();
    drop(renderer);
    assert!(counter.live() > 0);
    capture::submit(pending, &context, "typed-python-control-renderer-drop");
    assert_eq!(counter.live(), 0);
}
