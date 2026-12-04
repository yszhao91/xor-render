//! Storage与Uint32属性入口的实际颜色/HDR；覆盖Blend、Mask、镜像与交互边线。
use super::*;
use crate::{canvas_wgpu::CanvasRenderError, production::RenderAlphaMode};

#[test]
#[ignore = "真实GPU：Storage/144B Attributes、两主图与CAD、opaque/mask/blend/边线及实际13attr早拒绝"]
fn data_layers_raster_integer_attributes_and_all_material_paths_match_removed() {
    let (mut scene, assets) = fixture::data();
    let prototype = scene.objects[0].clone();
    scene.objects.clear();
    for (index, mode) in [
        RenderAlphaMode::Opaque,
        RenderAlphaMode::Mask,
        RenderAlphaMode::Blend,
    ]
    .into_iter()
    .enumerate()
    {
        for hidden in [false, true] {
            let mut object = prototype.clone();
            object.id = format!("coverage-{index}-{hidden}");
            object.position = [
                index as f32 * 0.6 - 0.6,
                if hidden { 0.15 } else { -0.15 },
                4.0 + f32::from(u8::from(hidden)) * 0.3,
            ];
            object.scale = [-0.2, 0.2, 0.2];
            object.selected = hidden;
            object.hovered = !hidden;
            object.layers = CanvasLayerMask::from_bits(if hidden { 1 << 31 } else { 1 });
            let surface = &mut object.material.inline_surface;
            surface.alpha_mode = mode;
            surface.alpha_cutoff = 0.35;
            surface.base_color = [
                0.2 + index as f32 * 0.3,
                0.4,
                0.8,
                if mode == RenderAlphaMode::Blend {
                    0.5
                } else {
                    0.8
                },
            ];
            scene.objects.push(object);
        }
    }
    for attributes in [false, true] {
        let context = fixture::context(attributes);
        let cfg = ProductionRendererConfig {
            gpu_visibility: false,
            gpu_mesh_lod: false,
            gpu_multi_draw: false,
            ..fixture::config()
        };
        let mut actual = fixture::renderer(&context, &scene, &assets, cfg);
        for mask in [1, 1 << 31, 0] {
            fixture::mask(&mut scene, mask);
            actual.set_scene(&scene);
            let mut removed = scene.clone();
            removed.objects.retain(|o| o.layers.bits() & mask != 0);
            let mut reference = fixture::renderer(&context, &removed, &assets, cfg);
            for style in [
                CanvasDisplayStyle::Shaded,
                CanvasDisplayStyle::ShadedEdges,
                CanvasDisplayStyle::Wireframe,
            ] {
                actual.set_display_style(style);
                reference.set_display_style(style);
                let a = fixture::draw(&mut actual, &context);
                let r = fixture::draw(&mut reference, &context);
                let label = format!("layers-raster-attributes{attributes}-{mask:08x}-{style:?}");
                fixture::equal(&label, &a, &r);
                fixture::save(&label, &actual, &a);
                assert_eq!(
                    actual.scene.instance_buffers.attribute_buffer().is_some(),
                    attributes
                );
            }
        }
        if attributes {
            super::raster_delta::verify(&mut actual, &context, &mut scene, &assets, cfg);
        }
    }
    // 13个真实授权属性不能读取location13；拒绝发生在全部PSO和场景seed创建之前。
    let context = fixture::context_with_attributes_limit(true, 13);
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_multi_draw: false,
        ..fixture::config()
    };
    let failure = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config)
        .err()
        .unwrap();
    super::super::image::save("layers-raster-real13attr-rejection","json",
        &serde_json::to_vec_pretty(&serde_json::json!({"actual_limits":format!("{:?}",context.device().limits()),"failure":format!("{failure:?}")})).unwrap());
    assert!(matches!(
        failure,
        CanvasRenderError::UnsupportedSceneVertexLayout {
            limit: "max_vertex_attributes",
            required: 14,
            available: 13
        }
    ));
}
