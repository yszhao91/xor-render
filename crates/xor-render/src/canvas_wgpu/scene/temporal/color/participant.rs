//! 与motion同一个Prelude，从latest submittedA读取颜色和旧view atlas映射；不发布或创建。
use super::super::{
    snapshot::{MotionCandidate, TemporalSnapshot},
    view_key::{previous_view, TemporalView},
};
use super::abi::{host, TemporalColorUniform};
use std::sync::Arc;

pub(in crate::canvas_wgpu::scene::temporal) fn prepare(
    candidate: &mut MotionCandidate,
    previous: Option<Arc<TemporalSnapshot>>,
    prelude: &mut wgpu::CommandEncoder,
) {
    let Some(frame) = candidate.color.as_mut() else {
        return;
    };
    let current = candidate
        .snapshot
        .color
        .as_mut()
        .expect("同计划颜色candidate");
    let previous = previous.filter(|old| {
        old.key == candidate.snapshot.key
            && old.color.as_ref().is_some_and(|color| {
                compatible(current.epoch, current.extent, color.epoch, color.extent)
            })
    });
    let previous_extent = previous
        .as_ref()
        .and_then(|old| old.color.as_ref())
        .map_or(frame.layout.extent, |color| color.extent);
    let mut bytes = vec![0u8; frame.layout.view_bytes as usize];
    let mut valid = false;
    for view in &candidate.snapshot.views {
        let old = previous
            .as_ref()
            .and_then(|old| previous_color_view(view, &old.views));
        let mut uniform = uniform_for(view, old, frame.layout.extent, previous_extent);
        if let Some(pair) = &frame.bindings.transport {
            current.traced = true;
            let source = previous
                .as_ref()
                .and_then(|s| s.color.as_ref())
                .filter(|prev| prev.traced)
                .and_then(|prev| prev.transport.as_ref());
            if let Some(source) = source.filter(|_| {
                view.cloud
                    .zip(old.and_then(|v| v.cloud))
                    .is_some_and(|(a, b)| super::transport::reusable(a, b, &uniform))
            }) {
                // 只复制天空。右侧光照格必须用本帧完整计算，不能随云层重投影。
                let mut size = source.texture.size();
                size.width = view.rect[2].div_ceil(2);
                size.height = view.rect[3].div_ceil(2);
                prelude.copy_texture_to_texture(
                    source.texture.as_image_copy(),
                    pair[0].texture.as_image_copy(),
                    size,
                );
                uniform.previous_host[3] = 1.;
                current.traced = false;
            }
        }
        valid |= uniform.flags[0] != 0;
        let first = (u64::from(view.slot) * frame.layout.view_stride) as usize;
        bytes[first..first + 256].copy_from_slice(bytemuck::bytes_of(&uniform));
    }
    // 同一已提交snapshot的四张纹理一起进B的私有input，取消A不能遗留它的覆盖。
    if valid {
        let previous = previous
            .as_ref()
            .expect("有效颜色必须有真实submitted source");
        for (source, target) in previous
            .color
            .as_ref()
            .unwrap()
            .surfaces
            .iter()
            .zip(&frame.bindings.inputs)
        {
            prelude.copy_texture_to_texture(
                source.texture.as_image_copy(),
                target.texture.as_image_copy(),
                source.texture.size(),
            );
        }
    }
    let mut staging = frame.staging.take().expect("TAA预付late暂存一次消费");
    staging.write_and_copy(prelude, &frame.bindings.uniform.buffer, &bytes);
    // Prelude真正执行/取消才退还A纹理、Binput/UB与真实deferred收费。
    let owners = (previous, frame.bindings.clone(), staging);
    xor_gpu::on_encoder_work_done(prelude, move || drop(owners));
}
pub(super) fn compatible(
    current_epoch: u64,
    current_extent: [u32; 2],
    previous_epoch: u64,
    previous_extent: [u32; 2],
) -> bool {
    current_epoch == previous_epoch && current_extent == previous_extent
}
pub(super) fn previous_color_view<'a>(
    current: &TemporalView,
    previous: &'a [TemporalView],
) -> Option<&'a TemporalView> {
    if !current.taa {
        return None;
    }
    previous_view(current, previous).filter(|view| view.taa)
}
/// 同版metadata的纯晚填规则；匹配必须已经来自实际latest submitted logical view。
pub(super) fn uniform_for(
    current: &TemporalView,
    previous: Option<&TemporalView>,
    current_extent: [u32; 2],
    previous_extent: [u32; 2],
) -> TemporalColorUniform {
    let mut uniform = TemporalColorUniform::invalid(current, current_extent);
    if let Some(old) = previous {
        uniform.previous_raster_view_projection = old.vp;
        uniform.previous_rect = old.rect.map(|value| value as f32);
        uniform.previous_host = host(previous_extent);
        uniform.previous_depth_params = old.depth_params;
        uniform.flags = [
            1,
            old.slot,
            current.slot,
            u32::from(
                old.sky_history
                    && current.sky_history
                    && old.depth_params[2] == 0.0
                    && current.depth_params[2] == 0.0,
            ),
        ];
        // 云场在世界点加相位处取样，前一帧同密度点必须加「当前减旧」的周期差。
        if let (Some(a), Some(b)) = (current.cloud, old.cloud) {
            if a.layer == b.layer && a.flash == b.flash {
                let delta = |i: usize| {
                    crate::canvas_scene::CanvasAtmosphere::centered_phase_m(
                        f64::from(a.phase_m[i]) - f64::from(b.phase_m[i]),
                    )
                };
                uniform.flags[3] = 2;
                uniform.current_host = [
                    a.eye_m[0],
                    a.eye_m[1],
                    a.eye_m[2],
                    a.layer[0] + 0.5 * a.layer[1],
                ];
                uniform.previous_host = [delta(0), 0., delta(1), 0.];
            }
        }
        uniform.jitter[2..].copy_from_slice(&old.jitter);
    }
    uniform
}
