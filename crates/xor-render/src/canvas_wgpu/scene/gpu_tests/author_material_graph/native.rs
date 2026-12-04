//! 原生程序在实际GPU与独立内建材质对照，参数实例共享程序，代码更新保旧编码读者。
use super::*;
use crate::production::RenderMaterialAsset;

const SOURCE: &str = r#"
fn helper(x:vec2<f32>)->vec2<f32>{return mat2x2<f32>(1.0,0.0,0.0,1.0)*x;}
fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{
    var values=array<f32,4>(0.5,0.5,0.25,0.0);
    let count=min(u32(max(p.roughness*8.0,0.0)),4u);
    var gain=0.0;
    for(var n=0u;n<count;n+=1u){let enabled:bool=values[n]>0.0;if enabled{gain+=values[n];}}
    var result=XorSurface();
    result.emissive=vec3<f32>(helper(p.emissive_color.xy),p.emissive_color.z)*gain*p.emissive_strength;
    result.roughness=p.roughness*2.0;
    result.connected=12u;
    return result;
}
"#;
fn compiled(source: &str) -> Arc<xor_asset::CompiledMaterialProgram> {
    xor_asset::compile_material_program(
        &xor_asset::MaterialProgramArtifact::Wgsl {
            interface: Default::default(),
            abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
            source: source.into(),
        },
        "gpu-native.wgsl",
    )
    .unwrap()
}

#[test]
#[ignore = "实际GPU：原生函数/动态循环、共享参数实例、原PSO更新与旧编码读者"]
fn native_wgsl_actual_gpu_matches_builtin_and_preserves_original_program_owners() {
    let context = base::context(false);
    let (mut actual, mut reference, mut assets) = fixture::sources(0.25, [2.0, 1.0, 0.5]);
    actual.objects.truncate(2);
    reference.objects.truncate(2);
    let program = compiled(SOURCE);
    for (index, (a, b)) in actual
        .objects
        .iter_mut()
        .zip(&mut reference.objects)
        .enumerate()
    {
        let roughness = if index == 0 { 0.25 } else { 0.125 };
        let gain = if index == 0 { 1.0 } else { 0.5 };
        // 两个真实opaque实例左右分离，避免第二套参数只落在被遮挡或排除AOV的Blend上。
        a.position = [if index == 0 { -0.85 } else { 0.85 }, 0.0, 0.0];
        a.scale = [0.55, 0.65, 1.0];
        a.material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Opaque;
        b.position = a.position;
        b.scale = a.scale;
        let mut material = RenderMaterialAsset {
            named_parameters: Default::default(),
            key: format!("native-{index}"),
            revision: 1,
            label: format!("native-{index}"),
            surface: a.material.inline_surface.clone(),
            textures: Default::default(),
            program: None,
        };
        material.surface.roughness = roughness;
        material.surface.emissive_color = [2.0, 1.0, 0.5];
        material.surface.emissive_strength = 1.0;
        material.program = Some(xor_asset::ReadyMaterialProgram::from_surface(
            program.clone(),
        ));
        a.material.inline_graph = None;
        a.material.slots = vec![material.key.clone()];
        b.material.inline_graph = None;
        b.material.inline_textures = Default::default();
        b.material.inline_surface = material.surface.clone();
        // 独立内建参考直接指定最终值；漏调Native Surface时不能沿原roughness假通过。
        b.material.inline_surface.roughness = roughness * 2.0;
        b.material.inline_surface.emissive_color = [2.0 * gain, gain, 0.5 * gain];
        assets.materials.push(material);
    }
    let samples = SceneMsaaMode::Disabled;
    let mut renderer = fixture::renderer(&context, 0, samples, 64, &actual, &assets);
    let first = fixture::draw(&mut renderer, &context, &actual, "native-first");
    let expected = fixture::reference(
        &context,
        &reference,
        &assets,
        samples,
        "native-built-in-reference",
    );
    capture::equal_surface(&first, &expected);
    let visible = first.raw[2]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| u32::from_le_bytes(*bytes))
        .filter(|id| *id != 0)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(visible.len(), 2, "两个参数实例必须真正写入不同像素的AOV");
    let directory = renderer
        .scene
        .mesh
        .author_programs
        .as_ref()
        .map(|p| &p.directory)
        .unwrap();
    assert_eq!(directory.programs().len(), 1, "参数实例共享同一真实程序");
    let digest = directory.digest();
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let original_live = counter.live();
    assert!(original_live > 0);
    let owners = renderer.scene.pipelines.author_programs.test_owners();
    let weak = Arc::downgrade(owners.first().expect("Native真实Main owner"));
    drop(owners);
    let old = capture::encode(&mut renderer, &context, &fixture::requests(&actual)).unwrap();
    assert_eq!(counter.live(), original_live, "暖编码不重复收费");
    let next =
        compiled(&SOURCE.replace("*gain*p.emissive_strength", "*gain*p.emissive_strength*0.5"));
    for material in &mut assets.materials {
        if material.program.is_some() {
            material.program = Some(xor_asset::ReadyMaterialProgram::from_surface(next.clone()));
            material.revision += 1;
        }
    }
    renderer.set_assets(&assets);
    renderer.set_scene(&actual);
    let updated = capture::encode(&mut renderer, &context, &fixture::requests(&actual)).unwrap();
    assert_ne!(fixture::digest(&renderer).unwrap(), digest);
    assert!(
        weak.upgrade().is_some(),
        "旧未提交编码必须继续持有真实Owner和票据"
    );
    assert_eq!(
        counter.live(),
        original_live * 2,
        "同族代码换代必须同时收费旧读者与新Main/Surface全部程序"
    );
    // 原共同帧参与者按编码顺序提交；保活不意味着可以在新帧之后倒序提交旧帧。
    let previous = capture::submit(old, &context, "native-retired-encoded-reader");
    capture::equal_surface(&first, &previous);
    let changed = capture::submit(updated, &context, "native-code-update");
    for object in &mut reference.objects {
        for c in &mut object.material.inline_surface.emissive_color {
            *c *= 0.5;
        }
    }
    let expected = fixture::reference(
        &context,
        &reference,
        &assets,
        samples,
        "native-updated-built-in",
    );
    capture::equal_surface(&changed, &expected);
    // 与既有lifecycle规则一致：完成后由下一帧退役已完成读者，才退款旧程序。
    fixture::draw(&mut renderer, &context, &actual, "native-after-retirement");
    assert!(weak.upgrade().is_none());
    assert_eq!(counter.live(), original_live);
    let last = capture::encode(&mut renderer, &context, &fixture::requests(&actual)).unwrap();
    drop(renderer);
    assert!(
        counter.live() > 0,
        "Renderer销毁后，最后编码仍持有真实程序票据"
    );
    capture::submit(last, &context, "native-renderer-drop-held-command");
    assert_eq!(counter.live(), 0, "最后GPU完成后所有Native程序额度退款");
}
