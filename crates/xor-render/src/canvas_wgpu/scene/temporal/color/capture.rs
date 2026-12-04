//! 同一个帧尾捕获解析depth/ID/reactive；颜色由真实TAA Pass直接写candidate。
use super::super::snapshot::MotionCandidate;
use crate::production::RenderWorkStats;
use std::sync::atomic::Ordering;

pub(in crate::canvas_wgpu::scene::temporal) fn encode(
    frame: &mut MotionCandidate,
    encoder: &mut wgpu::CommandEncoder,
    depth: &wgpu::Texture,
    id: &wgpu::Texture,
    reactive: &wgpu::Texture,
) -> RenderWorkStats {
    let Some(color) = frame.color.as_mut() else {
        return RenderWorkStats::default();
    };
    assert!(
        color.resolved.load(Ordering::Acquire) && !color.copied,
        "实际TAA完成后才能一次捕获颜色深度身份和覆盖"
    );
    let snapshot = frame.snapshot.color.as_ref().expect("同计划TAA snapshot");
    let expected = wgpu::Extent3d {
        width: color.layout.extent[0],
        height: color.layout.extent[1],
        depth_or_array_layers: 1,
    };
    for (source, target) in [depth, id, reactive]
        .into_iter()
        .zip(&snapshot.surfaces[1..])
    {
        assert_eq!(
            source.size(),
            expected,
            "当前解析源与TAA获准atlas必须同extent"
        );
        assert_eq!(
            source.format(),
            target.texture.format(),
            "解析depth/ID/reactive格式不能转换或猜测"
        );
        assert_eq!(source.sample_count(), 1);
        encoder.copy_texture_to_texture(
            source.as_image_copy(),
            target.texture.as_image_copy(),
            expected,
        );
    }
    color.copied = true;
    let owners = (snapshot.clone(), color.bindings.clone());
    xor_gpu::on_encoder_work_done(encoder, move || drop(owners));
    RenderWorkStats {
        texture_copy_commands: 3,
        texture_copy_bytes: color.layout.texture_bytes[1..].iter().sum(),
        ..Default::default()
    }
}
