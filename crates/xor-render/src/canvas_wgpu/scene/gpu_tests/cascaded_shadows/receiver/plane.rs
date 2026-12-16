//! 真实倾斜深度面及仅一个纹素的浅遮挡物，独立于生产投影拟合与采样实现。
use super::*;

pub(super) const PROBE: &str = r#"
@fragment fn plane_write(@builtin(position) pixel: vec4<f32>) -> @builtin(frag_depth) f32 {
    let uv = pixel.xy * 0.25;
    let blocker = all(vec2<i32>(pixel.xy) == vec2<i32>(2,1));
    return 0.25 + uv.x * 0.25 + uv.y * 0.125 - select(0.0, 0.03125, blocker);
}
@fragment fn plane_read(@builtin(position) pixel: vec4<f32>) -> @location(0) f32 {
    let i = u32(pixel.x);
    let uv = vec2<f32>(f32(i % 6u) / 5.0, 0.1875 + 0.25 * f32(i / 6u));
    let z = 0.25 + uv.x * 0.25 + uv.y * 0.125 - 0.001;
    let world = vec3<f32>(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y, z * 100.0);
    let normal = normalize(vec3<f32>(-12.5, 6.25, 1.0));
    return cascade_visibility(world, normal, normal, 0u);
}
"#;

pub(super) fn writer(device: &wgpu::Device, shader: &wgpu::ShaderModule) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("受控斜面写入"),
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("receiver_probe_vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("plane_write"),
            targets: &[],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

// 独立按九个双线性窗口积分被挡面积，不调用生产端的纹素合并和梯度函数。
fn coverage(center: f64, blocker: f64) -> f64 {
    [-1.0, 0.0, 1.0]
        .into_iter()
        .map(|d| {
            let at = (center * 4.0 - 0.5 + d).clamp(0.0, 3.0);
            (1.0 - (at - blocker).abs()).max(0.0)
        })
        .sum::<f64>()
        / 3.0
}

#[test]
#[ignore = "真实 GPU 逐纹素斜面比较与亚纹素接触阴影"]
fn cascaded_shadow_preserves_shallow_blocker_on_sloped_plane() {
    let ctx = f::context(false);
    let inputs = resources::ReceiverInputs::new(ctx.device(), 2, "plane");
    let actual = encoding::read(&ctx, &inputs, "plane", "shadow-plane");
    assert_eq!(actual.len(), 18);
    for (i, word) in actual.into_iter().enumerate() {
        let u = (i % 6) as f64 / 5.0;
        let v = 0.1875 + 0.25 * (i / 6) as f64;
        let expected = 1.0 - coverage(u, 2.0) * coverage(v, 1.0);
        let value = f64::from(f32::from_bits(word));
        assert!(
            (value - expected).abs() < 1e-6,
            "样本 {i} 实际 {value} 期望 {expected}"
        );
    }
}
