//! 单一完整视图使用工作组共享邻域。输出仍是原 R8，保留多视图裁剪和背景清除路径。
use crate::{canvas_wgpu::views::FrameViewsPlan, production::RenderWorkStats};
pub(super) fn enabled() -> bool {
    super::super::split_light::kernel::selected().tile
}

pub(super) fn bytes(views: &FrameViewsPlan, limits: &wgpu::Limits) -> u64 {
    let [view] = views.views() else { return 0 };
    if !enabled() || view.rect.x != 0 || view.rect.y != 0 {
        return 0;
    }
    let size = u64::from(view.rect.width.div_ceil(256)) * 256 * u64::from(view.rect.height);
    if size
        > limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
    {
        0
    } else {
        size
    }
}
fn source() -> String {
    use std::fmt::Write;
    let base = include_str!("screen_ao.wgsl");
    let header = base.split_once("@fragment").unwrap().0;
    let weights = base
        .split_once("    let planar=")
        .unwrap()
        .1
        .split_once("    return vec2<f32>(textureLoad(raw_ao")
        .unwrap()
        .0;
    let mut taps = String::new();
    for y in 0..5 {
        for x in 0..5 {
            writeln!(
                taps,
                "sum+=tile_weight(center-42u+{}u,p,n,vec2i({},{}));",
                20 * y + x,
                x - 2,
                y - 2
            )
            .unwrap();
        }
    }
    let tile = include_str!("tile.wgsl")
        .replace("// XOR_ORDERED_TAPS", &taps)
        .replace(
            "// XOR_BILATERAL_WEIGHT",
            &format!("let planar={weights}").replace("normalize(select(n,qn,valid))", "no.xyz"),
        );
    format!("{header}{tile}")
}
pub(super) struct Tile {
    pub layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}
impl Tile {
    pub fn new(device: &wgpu::Device, layout: wgpu::BindGroupLayout) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor AO tiled bilateral"),
            source: wgpu::ShaderSource::Wgsl(source().into()),
        });
        let groups = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor AO tiled inputs"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Xor AO tiled filter"),
            layout: Some(&groups),
            module: &shader,
            entry_point: Some("bilateral"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { pipeline, layout }
    }
    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        group: &wgpu::BindGroup,
        offset: u32,
        scratch: &wgpu::Buffer,
        dst: &wgpu::Texture,
    ) -> RenderWorkStats {
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Xor AO full-resolution tile"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[offset]);
            pass.dispatch_workgroups(dst.width().div_ceil(16), dst.height().div_ceil(8), 1);
        }
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: scratch,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(dst.width().div_ceil(256) * 256),
                    rows_per_image: None,
                },
            },
            dst.as_image_copy(),
            dst.size(),
        );
        #[cfg(debug_assertions)]
        {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                eprintln!("[ScreenTile] 16x8 taps=25 packed_bytes={}", scratch.size())
            });
        }
        RenderWorkStats {
            pipeline_bind_calls: 1,
            resource_bind_calls: 1,
            compute_dispatches: 1,
            texture_copy_commands: 1,
            texture_copy_bytes: u64::from(dst.width()) * u64::from(dst.height()),
            ..Default::default()
        }
    }
}
#[test]
fn filter_tile_preserves_order_and_validates() {
    let src = source();
    assert_eq!(src.matches("sum+=tile_weight").count(), 25);
    assert!(src.contains("center-42u+84u,p,n,vec2i(2,2)"));
    let m = wgpu::naga::front::wgsl::parse_str(&src)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&m)
    .unwrap();
}
