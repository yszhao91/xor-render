//! 三个Python程序验证custom UV真实求导、varying显式Grad与mip，以及实际调用路线。
use super::*;
use xor_asset::{TextureMagFilter, TextureMinFilter, TextureSamplerDescriptor, TextureUvTransform};

const EXPLICIT_GRAD: &str = r#"
def material():
    gradient_uv = uv() * 128.0
    dx = dpdx(gradient_uv)
    dy = dpdy(gradient_uv)
    if uv().x > 0.5:
        color = texture_grad("base_color", uv(), dx, dy).rgb
    else:
        color = texture_grad("base_color", uv(), -dx, -dy).rgb
    return surface(emissive=color, roughness=param("roughness") * 2.0)
"#;

#[test]
#[ignore = "实际GPU：Python custom UV/显式Grad/mip及Storage Direct/Count/Attributes独立oracle"]
fn typed_python_gpu_custom_uv_programs_are_visible_and_match_builtin_surface() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        let routes: &[u32] = if attributes { &[0] } else { &[0, 2] };
        for &route in routes {
            run(&context, attributes, route);
        }
    }
}

fn run(context: &Arc<xor_gpu::GpuContext>, attributes: bool, route: u32) {
    let (mut actual, mut reference, mut assets) = fixture::sources(0.25, [1.0, 0.0, 0.0]);
    let original = actual.objects[0].clone();
    actual.objects = (0..3)
        .map(|i| {
            let mut object = original.clone();
            object.id = format!("typed-custom-uv-object-{i}");
            object
        })
        .collect();
    reference.objects = actual.objects.clone();
    // 两个真实primitive生成同page同材质的两bin，Count不能靠三个不同程序单bin假通过。
    // 原夹具含fine→coarse链，各级必须保持相同材质槽合同，不能只改base而制造非法LOD。
    for mesh in &mut assets.meshes {
        mesh.submeshes[0].index_count = 3;
        let mut second = mesh.submeshes[0].clone();
        second.index_start = 3;
        mesh.submeshes.push(second);
    }
    let mut palette = support::texture(
        "typed-palette",
        true,
        2,
        vec![255, 0, 0, 255, 0, 255, 0, 255],
    );
    palette.mips.push(crate::production::RenderTextureMip {
        width: 1,
        height: 1,
        rgba8: vec![0, 0, 255, 255].into(),
    });
    assets.textures.push(palette);
    for (index, (a, b)) in actual
        .objects
        .iter_mut()
        .zip(&mut reference.objects)
        .enumerate()
    {
        let source = if index < 2 {
            let raw = [0.75, 0.25][index];
            format!(
                "def material():\n    coord = uv() * 0.01 + vec2({raw}, 0.5)\n    color = texture(\"base_color\", coord).rgb\n    return surface(emissive=color, roughness=param(\"roughness\") * 2.0)\n"
            )
        } else {
            EXPLICIT_GRAD.into()
        };
        let program = support::compiled(&source);
        assert!(
            program.requires_specialization(),
            "三个程序均先求真实导数，须专用调用；显式Grad允许varying分支"
        );
        let surface = crate::production::RenderMaterialSurface {
            roughness: [0.125, 0.375, 0.25][index],
            emissive_strength: 1.0,
            ..Default::default()
        };
        let mut textures = RenderMaterialTextures {
            base_color: Some("typed-palette".into()),
            ..Default::default()
        };
        textures.coordinates.base_color = Some(TextureUvTransform {
            offset: [0.5, 0.0],
            ..Default::default()
        });
        textures.samplers.base_color = Some(TextureSamplerDescriptor {
            mag_filter: TextureMagFilter::Nearest,
            min_filter: if index < 2 {
                TextureMinFilter::Nearest
            } else {
                TextureMinFilter::NearestMipmapNearest
            },
            ..Default::default()
        });
        let key = format!("typed-custom-uv-{index}");
        assets
            .materials
            .push(support::material(&key, surface.clone(), textures, program));
        a.position = [(index as f32 - 1.0) * 1.1, 0.0, 0.0];
        a.scale = [0.4, 0.65, 1.0];
        support::bind(a, &key);
        b.position = a.position;
        b.scale = a.scale;
        b.material.inline_graph = None;
        b.material.inline_textures = Default::default();
        b.material.inline_surface = surface;
        b.material.inline_surface.roughness *= 2.0;
        // 手算：前两支锁level0，repeat后分别红/绿；第三支像素梯度放大128倍，采末级1蓝。
        b.material.inline_surface.emissive_color = match index {
            0 => [1.0, 0.0, 0.0],
            1 => [0.0, 1.0, 0.0],
            _ => [0.0, 0.0, 1.0],
        };
    }
    let samples = SceneMsaaMode::Disabled;
    let label = format!("typed-python-custom-uv-attributes{attributes}-route{route}");
    let mut renderer = fixture::renderer(context, route, samples, 128, &actual, &assets);
    let observed = fixture::draw(
        &mut renderer,
        context,
        &actual,
        &format!("{label}-main-surface"),
    );
    let expected = fixture::reference(
        context,
        &reference,
        &assets,
        samples,
        &format!("{label}-builtin"),
    );
    capture::equal_surface(&observed, &expected);
    support::visible(&observed, 3);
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
        3
    );
    assert_eq!(renderer.scene.pipelines.storage_instances, !attributes);
    let work = &renderer.diagnostics().work;
    fact(
        &format!("{label}-work"),
        serde_json::json!({
            "attributes":attributes,"route":route,"diagnostics":renderer.diagnostics(),
            "count_admission_reason":context.indexed_indirect_count_support().reason().as_str(),
            "live_author_pipelines":renderer.scene.pipelines.author_programs.counter.live(),
        }),
    );
    assert!(work.indexed_draw_calls > 0);
    if route == 2 {
        assert!(
            renderer
                .scene
                .mesh
                .indirect_runs
                .visible
                .surface
                .iter()
                .filter(|run| run.bins.end - run.bins.start >= 2)
                .count()
                >= 3,
            "每个程序必须具有可真实Count的两bin兼容段"
        );
        assert!(work.indirect_indexed_draw_calls > 0);
        match context.indexed_indirect_count_support().reason() {
            xor_gpu::IndexedIndirectCountReason::Supported => {
                assert!(renderer.diagnostics().capabilities.gpu_multi_draw_count);
                assert!(renderer.scene.draw_count_active_views[0]);
                assert!(
                    work.multi_draw_indexed_indirect_count_calls > 0,
                    "获准后必须执行真实Count API，不能只凭设备feature宣称覆盖"
                );
            }
            xor_gpu::IndexedIndirectCountReason::Dx12FirstInstanceUnavailable => {
                // 原Core29明确禁用未闭合的DX12 Count补偿；验证真实fixed MDI，不能强开绕过准入。
                assert_eq!(context.adapter().get_info().backend, wgpu::Backend::Dx12);
                assert!(!renderer.diagnostics().capabilities.gpu_multi_draw_count);
                assert!(work.multi_draw_indexed_indirect_calls > 0);
                assert_eq!(work.multi_draw_indexed_indirect_count_calls, 0);
            }
            reason => panic!("本专项出现未经预计的Count准入原因：{reason:?}"),
        }
    } else {
        assert_eq!(work.indirect_indexed_draw_calls, 0);
        assert_eq!(work.multi_draw_indexed_indirect_count_calls, 0);
    }
}
