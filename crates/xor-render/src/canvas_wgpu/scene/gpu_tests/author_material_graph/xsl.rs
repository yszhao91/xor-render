//! XSL源码沿原场景/材质候选发布，在真实GPU比较独立内建材质与AOV。
use super::*;
use crate::production::RenderMaterialAsset;
#[test]
#[ignore = "真实GPU：Python XSL源码与原内建材质逐像素比较"]
fn xsl_python_actual_gpu_matches_builtin_material_reference() {
    let context = base::context(false);
    let source = r#"
def material():
    c = vec3(2.0,1.0,0.5)
    if param("metallic") > 0.5:
        c = c * 2.0
    else:
        c = c * 1.0
    r = 0.25
    for i in range(2):
        r = r * 1.0
    count = 1
    count = copied = count + 1
    c = c * float(count + copied) * 0.25
    return surface(roughness=r,emissive=c)
"#;
    let program = xor_xsl::compile_python(source, "actual.xsl").unwrap();
    assert!(program.as_graph().is_none());
    let (mut actual, mut reference, mut assets) = fixture::sources(0.25, [2.0, 1.0, 0.5]);
    for (index, a) in actual.objects.iter_mut().enumerate() {
        a.material.inline_surface.metallic = 0.0;
        let key = format!("python-xsl-{index}");
        assets.materials.push(RenderMaterialAsset {
            named_parameters: Default::default(),
            key: key.clone(),
            revision: 1,
            label: key.clone(),
            surface: a.material.inline_surface.clone(),
            textures: a.material.inline_textures.clone(),
            program: Some(xor_asset::ReadyMaterialProgram::from_surface(
                program.clone(),
            )),
        });
        a.material.use_inline = false;
        a.material.inline_graph = None;
        a.material.slots = vec![key];
    }
    for r in &mut reference.objects {
        r.material.inline_surface.metallic = 0.0;
    }
    let samples = SceneMsaaMode::Disabled;
    let mut renderer = fixture::renderer(&context, 0, samples, 64, &actual, &assets);
    let actual = fixture::draw(&mut renderer, &context, &actual, "xsl-python-actual");
    let expected = fixture::reference(
        &context,
        &reference,
        &assets,
        samples,
        "xsl-python-reference",
    );
    capture::equal_surface(&actual, &expected);
}
