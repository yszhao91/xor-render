//! 主图/真实深度/轻量阴影共同剪裁，覆盖两数据入口及镜像双面背面。
use super::*;
use crate::production::RenderAlphaMode;

#[test]
#[ignore = "真实GPU：Alpha Mask颜色/深度/阴影孔洞对照f64方程，Storage/属性与镜像双面"]
fn production_alpha_mask_depth_and_shadow_follow_independent_coverage() {
    for storage in [true, false] {
        let (device, queue) = device_with_limits(
            false,
            (!storage).then(|| wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            }),
        );
        let config = ProductionRendererConfig {
            gpu_visibility: false,
            shadow_quality: ShadowQuality::Disabled,
            bloom: crate::production::BloomConfig {
                enabled: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        for mirrored in [false, true] {
            let (mut scene, assets) = super::alpha_reference::fixture(mirrored);
            renderer.set_assets(&assets);
            renderer.set_scene(&scene);
            render_frame(&mut renderer, &device, &queue);
            let opaque = super::hdr_probe::capture(&renderer, &device, &queue, config);
            let mut empty = scene.clone();
            empty.objects.clear();
            let mut background = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
            background.set_scene(&empty);
            let background = super::image::pixels(
                &render_frame(&mut background, &device, &queue),
                &device,
                &queue,
            );
            let opaque_shadow = super::mirrored_reference::shadow(&renderer, &device, &queue);
            let view = renderer.camera.view_projection(1.0);
            let light = renderer.scene.lighting.light_view_projection;
            for (base_alpha, cutoff) in [
                (1.0, 0.0),
                (1.0, 0.5),
                (1.0, 1.0),
                (1.0, 1.01),
                (0.25, 0.4),
                (0.75, 0.4),
            ] {
                scene.objects[0].material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
                scene.objects[0].material.inline_surface.alpha_cutoff = cutoff;
                scene.objects[0].material.inline_surface.base_color[3] = base_alpha;
                renderer.set_scene(&scene);
                render_frame(&mut renderer, &device, &queue);
                let actual = super::hdr_probe::capture(&renderer, &device, &queue, config);
                let shadow = super::mirrored_reference::shadow(&renderer, &device, &queue);
                let main_count = super::alpha_reference::compare_depth(
                    &actual.depth,
                    &opaque.depth,
                    view,
                    mirrored,
                    cutoff / base_alpha,
                    0.0, // 主图 Reverse-Z。
                );
                let shadow_count = super::alpha_reference::compare_depth(
                    &shadow,
                    &opaque_shadow,
                    light,
                    mirrored,
                    cutoff / base_alpha,
                    1.0, // 阴影使用正向深度。
                );
                for index in 0..4096 {
                    let Some(sampled) = super::alpha_reference::alpha(index, view, mirrored) else {
                        continue;
                    };
                    let alpha = sampled * f64::from(base_alpha);
                    if (alpha - f64::from(cutoff)).abs() < 0.001 {
                        continue;
                    }
                    let expected = if alpha >= f64::from(cutoff) {
                        &opaque.final_image
                    } else {
                        &background
                    };
                    assert_eq!(
                        &actual.final_image[index * 4..index * 4 + 4],
                        &expected[index * 4..index * 4 + 4],
                        "颜色剪裁必须与独立覆盖一致 index={index} cutoff={cutoff}"
                    );
                }
                let name = format!(
                    "alpha-storage{storage}-mirrored{mirrored}-factor{base_alpha}-cutoff{cutoff}"
                );
                super::image::save(&name, "rgba", &actual.final_image);
                super::image::save(&(name.clone() + "-depth"), "depth32f", &actual.depth);
                super::image::save(&(name.clone() + "-shadow"), "depth32f", &shadow);
                if cutoff == 0.0 {
                    assert_eq!(actual.final_image, opaque.final_image);
                } else {
                    assert_ne!(
                        actual.final_image, opaque.final_image,
                        "孔洞必须影响真实颜色"
                    );
                }
                eprintln!(
                    "Alpha storage={storage} mirrored={mirrored} factor={base_alpha} cutoff={cutoff} main={main_count} shadow={shadow_count}"
                );
            }
            for (alpha, cutoff) in [(0_u8, 0.0_f32), (255, 1.0)] {
                let mut constant = assets.clone();
                constant.textures[0].revision += u64::from(alpha) + 1;
                constant.textures[0].mips[0].width = 1;
                constant.textures[0].mips[0].rgba8 = vec![255, 255, 255, alpha].into();
                scene.objects[0].material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
                scene.objects[0].material.inline_surface.alpha_cutoff = cutoff;
                scene.objects[0].material.inline_surface.base_color[3] = 1.0;
                renderer.set_assets(&constant);
                renderer.set_scene(&scene);
                render_frame(&mut renderer, &device, &queue);
                let equal = super::hdr_probe::capture(&renderer, &device, &queue, config);
                let shadow = super::mirrored_reference::shadow(&renderer, &device, &queue);
                assert_eq!(
                    equal.final_image, opaque.final_image,
                    "alpha==cutoff必须保留"
                );
                assert_eq!(equal.depth, opaque.depth);
                assert_eq!(shadow, opaque_shadow);
                let name = format!("alpha-equal-storage{storage}-mirrored{mirrored}-alpha{alpha}");
                super::image::save(&name, "rgba", &equal.final_image);
                super::image::save(&(name.clone() + "-depth"), "depth32f", &equal.depth);
                super::image::save(&(name + "-shadow"), "depth32f", &shadow);
                eprintln!(
                    "Alpha equality storage={storage} mirrored={mirrored} alpha={alpha} cutoff={cutoff} PASS"
                );
            }
        }
    }
}

#[test]
#[ignore = "真实GPU：硬遮罩临界一ULP、等值通过及旧哨兵"]
fn production_hard_mask_precision_keeps_equal_cutoff() {
    use wgpu::util::DeviceExt;
    let context = super::shared_surface::fixture::context(false);
    let device = context.device();
    // 以Storage传入精确f32，路径不经过顶点插值、UNORM硬件采样或常量折叠。
    // 25/255取最近f32；独立CPU参照将每次乘积舍入后，新旧顺序恰相差一个ULP。
    let [vertex, factor, texel, legacy, cutoff] = [
        0x3f55_eafd_u32,
        0x3f15_9a11,
        0x3dc8_c8c9,
        0x3d44_1804,
        0x3d44_1805,
    ];
    let input = [
        legacy,
        cutoff,
        cutoff + 1,
        (-1.0_f32).to_bits(),
        (-2.0_f32).to_bits(),
    ]
    .map(|threshold| [vertex, factor, texel, threshold]);
    let input_words = bytemuck::cast_slice(&input);
    let cases = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("硬遮罩精确f32输入"),
        contents: input_words,
        usage: wgpu::BufferUsages::STORAGE,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("硬遮罩精确f32回读"),
        size: cases.size(),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let source = concat!(
        include_str!("../alpha_coverage/hard_mask.wgsl"),
        r#"
@group(0) @binding(0) var<storage,read> cases: array<vec4<u32>>;
@group(0) @binding(1) var<storage,read_write> answers: array<vec4<u32>>;
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let value = bitcast<vec4<f32>>(cases[id.x]);
    let opacity = hard_mask_opacity(value.x, value.y, value.z);
    // 负控直接取固定独立参照，不再实现旧阴影乘法。
    let previous = bitcast<f32>(0x3d441804u);
    answers[id.x] = vec4<u32>(bitcast<u32>(opacity),
        u32(hard_mask_discards(opacity, value.w)),
        u32(hard_mask_discards(previous, value.w)), cases[id.x].w);
}
"#,
    );
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("生产硬遮罩WGSL数值核"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("硬遮罩等值门复现"),
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: cases.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(input.len() as u32, 1, 1);
    }
    context.queue().submit([encoder.finish()]);
    super::image::save("hard-mask-threshold-input", "u32", input_words);
    let actual =
        super::geometry_paging::observation::words(&context, &output, "hard-mask-threshold-output");
    let [below, equal, above, opaque, blend] = input.map(|row| row[3]);
    let expected = [
        [cutoff, 0, 0, below],
        [cutoff, 0, 1, equal],
        [cutoff, 1, 1, above],
        [cutoff, 0, 0, opaque],
        [cutoff, 0, 0, blend],
    ];
    assert_eq!(actual.as_slice(), expected.as_flattened());
    eprintln!(
        "HardMask 精确GPU临界值 PASS {:?}",
        context.adapter().get_info()
    );
}
