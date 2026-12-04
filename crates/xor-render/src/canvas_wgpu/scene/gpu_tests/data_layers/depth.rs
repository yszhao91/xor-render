//! M1公共superset保持不压缩；真实逐view深度及全部HZB mip消费权威层。
use super::*;
use crate::canvas_scene::CanvasLayerMask;

#[test]
#[ignore = "真实GPU：隐藏前景Opaque与移除参考的M1深度/HZB相同，mask0完整clear，superset不冒充可见count"]
fn data_layers_m1_depth_and_all_hzb_mips_filter_hidden_foreground() {
    let context = fixture::context(false);
    let (scene, assets) = input();
    let mut removed = scene.clone();
    removed
        .objects
        .retain(|object| object.layers.bits() & 1 != 0);
    let config = ProductionRendererConfig {
        gpu_mesh_lod: false,
        gpu_spatial_visibility: false,
        gpu_occlusion_producer: true,
        ..fixture::config()
    };
    let mut actual = fixture::renderer(&context, &scene, &assets, config);
    let mut reference = fixture::renderer(&context, &removed, &assets, config);
    let masked = fixture::draw(&mut actual, &context);
    let expected = fixture::draw(&mut reference, &context);
    fixture::equal("e49-layers-m1-hidden", &masked, &expected);
    fixture::save("e49-layers-m1-hidden", &actual, &masked);
    let depth = read(&actual, &context, "e49-layers-m1-hidden", false);
    let expected = read(&reference, &context, "e49-layers-m1-removed", false);
    assert_eq!(depth, expected, "隐藏前景不能写入M1深度或任何HZB mip");
    let selected_hidden = selected(&actual, &context, "e49-layers-m1-hidden");
    assert_eq!(
        selected_hidden, 2,
        "公共seed集合包含隐藏前景，Count未按view压缩"
    );
    assert_eq!(selected(&reference, &context, "e49-layers-m1-removed"), 1);
    let mut all = scene.clone();
    fixture::mask(&mut all, u32::MAX);
    actual.set_scene(&all);
    let full = fixture::draw(&mut actual, &context);
    let all_depth = read(&actual, &context, "e49-layers-m1-all", false);
    assert_ne!(depth, all_depth, "前景必须真正改变M1深度，不能空场景通过");
    assert_ne!(masked.hdr, full.hdr);
    fixture::save("e49-layers-m1-all", &actual, &full);
    fixture::mask(&mut all, 0);
    actual.set_scene(&all);
    let clear = fixture::draw(&mut actual, &context);
    read(&actual, &context, "e49-layers-m1-zero", true);
    assert_eq!(
        selected(&actual, &context, "e49-layers-m1-zero"),
        selected_hidden
    );
    fixture::save("e49-layers-m1-zero", &actual, &clear);
}

fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, _) = fixture::data();
    let mut back = CanvasSceneObject::new("visible-back", CanvasSceneShape::Cube);
    back.position = [0.0, 0.0, 0.0];
    back.scale = [2.0, 2.0, 0.2];
    back.material.inline_surface.unlit = true;
    back.material.inline_surface.base_color = [0.1, 0.2, 0.8, 1.0];
    let mut front = CanvasSceneObject::new("hidden-front", CanvasSceneShape::Cube);
    front.layers = CanvasLayerMask::from_bits(1 << 31);
    front.position = [0.0, 0.0, 1.0];
    front.scale = [1.0, 1.0, 0.2];
    front.material.inline_surface.unlit = true;
    front.material.inline_surface.base_color = [0.8, 0.1, 0.1, 1.0];
    scene.objects = vec![back, front];
    fixture::mask(&mut scene, 1);
    (scene, RenderAssetSnapshot::default())
}

fn read(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
    clear: bool,
) -> Vec<Vec<u32>> {
    let views = renderer.scene.occlusion.test_views();
    assert_eq!(views.len(), 3, "全部共享相机的生产Canvas view");
    let mut all = Vec::new();
    for view in views {
        let mut textures = vec![(&view.depth.0, 0, view.extent)];
        textures.extend(
            view.mips
                .iter()
                .enumerate()
                .map(|(mip, &extent)| (&view.hzb.0, mip as u32, extent)),
        );
        for (index, (texture, mip, extent)) in textures.into_iter().enumerate() {
            let raw = super::super::occlusion_producer::readback::texture(
                context.device(),
                context.queue(),
                texture,
                mip,
                extent,
            );
            assert_eq!(raw.len(), (extent[0] * extent[1]) as usize);
            assert!(raw.iter().all(|&word| f32::from_bits(word).is_finite()
                && (0.0..=1.0).contains(&f32::from_bits(word))));
            if clear {
                assert!(
                    raw.iter().all(|&word| word == 0.0_f32.to_bits()),
                    "slot{} texture{index} mip{mip}全部clear",
                    view.slot
                );
            } else if index == 0 {
                assert!(
                    raw.iter().any(|&word| {
                        let value = f32::from_bits(word);
                        value > 0.0 && value <= 1.0
                    }),
                    "slot{}真实可见几何",
                    view.slot
                );
            }
            super::super::image::save(
                &format!("{label}-slot{}-texture{index}-mip{mip}", view.slot),
                "u32",
                bytemuck::cast_slice(&raw),
            );
            all.push(raw);
        }
    }
    all
}

fn selected(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) -> usize {
    let owners = renderer.scene.occlusion.test_catalog_buffers().unwrap();
    let bins = super::super::geometry_paging::observation::words(
        context,
        &owners[1].0,
        &format!("{label}-bins"),
    );
    let args = super::super::geometry_paging::observation::words(
        context,
        &owners[3].0,
        &format!("{label}-args"),
    );
    bins.as_chunks::<8>()
        .0
        .iter()
        .zip(args.as_chunks::<5>().0)
        .enumerate()
        .filter(|(index, (bin, _))| bin[7] as usize == *index)
        .map(|(_, (_, arg))| arg[1] as usize)
        .sum()
}
