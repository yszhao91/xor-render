//! 原public render_frame先编码；随后同一真实encoder复制私有TAA纹理/观察late Uniform。
use super::super::capture as motion;
use super::*;

pub(super) struct Pending {
    motion: motion::Pending,
    pub inputs: owners::Inputs,
    copies: [wgpu::Texture; 6],
    uniforms: wgpu::Buffer,
}
pub(super) struct Capture {
    pub motion: motion::Capture,
    pub inputs: [Vec<u8>; 4],
    pub resolved: Vec<u8>,
    pub reactive: Vec<u8>,
    pub uniforms: Vec<u32>,
}
impl Capture {
    pub(super) fn flags(&self, slot: usize) -> [u32; 4] {
        self.uniforms[slot * 16..slot * 16 + 4].try_into().unwrap()
    }
    pub(super) fn valid(&self, expected: bool) {
        for slot in 0..2 {
            assert_eq!(
                self.flags(slot)[0],
                u32::from(expected),
                "实际TAA late Uniform资格"
            );
            assert_eq!(self.flags(slot)[2], slot as u32);
            assert_eq!(
                self.flags(slot)[3],
                0,
                "Preview屏幕梯度不能套世界天空history"
            );
        }
        super::super::oracle::validity(&self.motion, expected);
    }
    pub(super) fn previous_is(&self, previous: &Self) {
        assert_eq!(
            self.inputs[0], previous.resolved,
            "实际private color必须来自latest submitted immutable candidate"
        );
        assert_eq!(
            self.inputs[1], previous.motion.raw[0],
            "实际private depth必须同版"
        );
        assert_eq!(
            self.inputs[2], previous.motion.raw[2],
            "实际private原对象ID必须同版"
        );
        assert_eq!(
            self.inputs[3], previous.reactive,
            "实际private覆盖必须逐字节来自同一latest submitted mask，不能读当前或取消A"
        );
        for slot in 0..2 {
            assert_eq!(
                &self.uniforms[slot * 16 + 6..slot * 16 + 8],
                &previous.uniforms[slot * 16 + 4..slot * 16 + 6],
                "previous jitter只能来自同一个已提交snapshot"
            );
        }
    }
    pub(super) fn current_only(&self) {
        assert_eq!(
            self.resolved, self.motion.hdr,
            "invalid history必须逐字节直通actual current HDR"
        );
    }
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let mut pending = motion::encode(renderer, context, requests)?;
    let inputs = owners::inputs(renderer);
    let copies = [
        inputs.color.color_input().0,
        inputs.color.depth_input().0,
        inputs.color.id_input().0,
        inputs.color.reactive_input().0,
        inputs.color.candidate_color().0,
        renderer
            .scene
            .targets
            .as_ref()
            .unwrap()
            .reactive_texture()
            .unwrap(),
    ]
    .map(|source| copy(context.device(), pending.frame.encoder_mut(), source));
    let uniforms = probe::encode(context.device(), pending.frame.encoder_mut(), &inputs.color);
    Ok(Pending {
        motion: pending,
        inputs,
        copies,
        uniforms,
    })
}
pub(super) fn submit(pending: Pending, context: &Arc<GpuContext>, label: &str) -> Capture {
    let motion = motion::submit(pending.motion, context, label);
    let read = |index, bytes| {
        super::super::super::target_budget::support::read(
            &pending.copies[index],
            bytes,
            context.device(),
            context.queue(),
        )
    };
    let result = Capture {
        motion,
        inputs: [read(0, 8), read(1, 4), read(2, 4), read(3, 1)],
        resolved: read(4, 8),
        reactive: read(5, 1),
        uniforms: super::super::super::visibility::read_buffer(
            context.device(),
            context.queue(),
            &pending.uniforms,
            0,
            pending.uniforms.size(),
        ),
    };
    save(label, &result);
    result
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    observed: &mut Vec<owners::Inputs>,
    label: &str,
) -> Capture {
    let pending = encode(renderer, context, requests).unwrap();
    observed.push(pending.inputs.clone());
    submit(pending, context, label)
}
fn copy(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    source: &wgpu::Texture,
) -> wgpu::Texture {
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("E69 actual immutable TAA observation"),
        size: source.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: source.format(),
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    encoder.copy_texture_to_texture(
        source.as_image_copy(),
        target.as_image_copy(),
        source.size(),
    );
    target
}
fn save(label: &str, capture: &Capture) {
    let mut bank = Vec::new();
    let mut roles = Vec::new();
    for (role, bytes) in [
        ("actual_previous_color", capture.inputs[0].as_slice()),
        ("actual_previous_depth", capture.inputs[1].as_slice()),
        ("actual_previous_id", capture.inputs[2].as_slice()),
        ("actual_previous_reactive", capture.inputs[3].as_slice()),
        ("actual_candidate_color", capture.resolved.as_slice()),
        ("actual_resolved_reactive", capture.reactive.as_slice()),
        (
            "actual_late_uniform_words",
            bytemuck::cast_slice(&capture.uniforms),
        ),
    ] {
        roles.push(serde_json::json!({"role":role,"offset":bank.len(),"bytes":bytes.len()}));
        bank.extend_from_slice(bytes);
    }
    let metadata = serde_json::to_vec(
        &serde_json::json!({"extent":EXTENT,"sequence":capture.motion.submission,
        "bank":roles,"original_surface_capture":format!("{label}.motion")}),
    )
    .unwrap();
    let mut evidence = b"XORTAA01".to_vec();
    evidence.extend_from_slice(&(metadata.len() as u64).to_le_bytes());
    evidence.extend(metadata);
    evidence.extend(bank);
    super::super::super::image::save(label, "taa", &evidence);
}
