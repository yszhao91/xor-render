//! actual BG句柄必须和其原owner票据保持到真实submit/回读结束。
use super::*;
pub(super) fn read(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    pipeline: &wgpu::RenderPipeline,
    label: &str,
) -> Vec<u8> {
    let scene = &renderer.scene;
    let materials = scene.materials.as_ref().unwrap();
    let paired = materials.test_bindings_with_resources();
    let group = materials.bind_group(&scene.mesh.batches[0].material_key);
    let actual_owners = &paired.iter().find(|(bg, _)| bg == group).unwrap().1;
    let target = super::super::super::target_budget::support::texture(
        context.device(),
        wgpu::TextureFormat::Rgba32Uint,
        [5, 15],
    );
    let view = target.create_view(&Default::default());
    let mut encoder = context.device().create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(
            0,
            scene.uniform_bind_group.gpu(),
            &[scene.view_uniforms.offset(0)],
        );
        pass.set_bind_group(1, group, &[]);
        pass.set_bind_group(2, scene.lighting_bindings_for_view(0), &[]);
        pass.draw(0..3, 0..1);
    }
    context.queue().submit([encoder.finish()]);
    let raw = super::super::super::target_budget::support::read(
        &target,
        16,
        context.device(),
        context.queue(),
    );
    super::super::super::image::save(label, "u32le", &raw);
    f::json(
        label,
        serde_json::json!({"extent":[5,15],
        "layout":"RGBA32Uint f32bits; row=5*mip+slot, x=texel, absent/outside=0",
        "actual_original_bg_lease_fees":actual_owners.iter().map(|l|(l.id(),l.bytes())).collect::<Vec<_>>(),
        "reference":"handwritten immutable RGBA mip chain uploaded through production, no filter oracle"}),
    );
    drop(paired);
    raw
}
