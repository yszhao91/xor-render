//! 冷诊断直接读已提交的GPU逐视口LOD参数；窗口逐帧路径不分配、不触发映射。
use super::terrain::catalog::TerrainPatchGpu;
use crate::canvas_wgpu::WgpuCanvasRenderer;
use std::time::Duration;
use wgpu::util::DrawIndexedIndirectArgs;

/// 原LOD三角命令区的统计。光栅通道重放、阴影、线框与片元覆盖另计。
#[derive(Debug, Default, serde::Serialize)]
pub struct LodSubmissionStats {
    pub triangle_argument_slots: u32,
    pub nonempty_triangle_commands: u32,
    /// 各命令的index_count × instance_count之和，含所有使用该LOD目录的物体。
    pub instanced_triangle_indices: u64,
    /// GPU在剔除前为全部地形patch确定的等级和接缝掩码分布。
    pub terrain_patches_by_level: Vec<u32>,
    pub terrain_patches_by_seam_mask: [u32; 16],
}

impl WgpuCanvasRenderer {
    /// 在调用者提交本帧后显式阻塞采样。无活动LOD的视口返回None。
    pub fn read_submitted_lod(&self, view: usize) -> Result<Option<LodSubmissionStats>, String> {
        let scene = &self.scene;
        if !*scene.lod_active_views.get(view).ok_or("LOD视口槽越界")? {
            return Ok(None);
        }
        let lod = scene.lod.as_ref().ok_or("活动LOD缺少GPU目录")?;
        let context = self.gpu_context.as_ref().ok_or("LOD诊断缺少GPU设备")?;
        let device = context.device();
        let (args, args_lease) = lod.draw_count_args();
        let (selected, selected_lease, source_count) = lod.temporal_selected();
        let args_bytes = u64::from(lod.bin_count()) * size_of::<DrawIndexedIndirectArgs>() as u64;
        let selected_bytes = u64::from(source_count) * 4;
        let total = args_bytes + selected_bytes;
        if args_bytes == 0 || selected_bytes == 0 || total > device.limits().max_buffer_size {
            return Err("活动LOD诊断缓冲尺寸无效或超过设备上限".into());
        }
        let mut reservation = scene
            .capture_resource_budget()
            .reserve(total)
            .map_err(|e| format!("LOD诊断读回预算不足：{e:?}"))?;
        let lease = reservation
            .lease(total)
            .map_err(|e| format!("LOD读回票据失败：{e:?}"))?;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor submitted view LOD readback"),
            size: total,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        // 每视口先三角、后线框，选层表按原logical source顺序。
        encoder.copy_buffer_to_buffer(args, view as u64 * 2 * args_bytes, &readback, 0, args_bytes);
        encoder.copy_buffer_to_buffer(
            selected,
            view as u64 * selected_bytes,
            &readback,
            args_bytes,
            selected_bytes,
        );
        let (tx, rx) = std::sync::mpsc::channel();
        encoder.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        let owners = (args_lease.clone(), selected_lease.clone(), lease.clone());
        encoder.on_submitted_work_done(move || drop(owners));
        let submission = context.queue().submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            })
            .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let mapped = readback.slice(..).get_mapped_range();
        let (args, selected) = mapped.split_at(args_bytes as usize);
        let stats = summarize(args, selected, &scene.mesh.terrain.rows);
        drop(mapped);
        readback.unmap();
        stats.map(Some)
    }
}

fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().expect("完整GPU u32"))
}

fn summarize(
    args: &[u8],
    selected: &[u8],
    patches: &[TerrainPatchGpu],
) -> Result<LodSubmissionStats, String> {
    let stride = size_of::<DrawIndexedIndirectArgs>();
    let mut stats = LodSubmissionStats {
        triangle_argument_slots: (args.len() / stride) as u32,
        ..Default::default()
    };
    for arg in args.chunks_exact(stride) {
        let command = bytemuck::pod_read_unaligned::<DrawIndexedIndirectArgs>(arg);
        let work = u64::from(command.index_count) * u64::from(command.instance_count);
        if work > 0 {
            stats.nonempty_triangle_commands += 1;
            stats.instanced_triangle_indices = stats
                .instanced_triangle_indices
                .checked_add(work)
                .ok_or("LOD实际索引数溢出")?;
        }
    }
    for row in patches {
        let offset = row.source[0] as usize * 4;
        let choice = word(
            selected
                .get(offset..offset + 4)
                .ok_or("地形patch缺少实际GPU选层")?,
        );
        let level = choice / 16;
        if level > row.source[3] {
            return Err("GPU选层超出地形等级".into());
        }
        let levels = &mut stats.terrain_patches_by_level;
        if levels.len() <= level as usize {
            levels.resize(level as usize + 1, 0);
        }
        levels[level as usize] += 1;
        stats.terrain_patches_by_seam_mask[(choice % 16) as usize] += 1;
    }
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_actual_indexed_instances_and_maps_selected_by_logical_source() {
        let args = [[12u32, 2, 0, 10, 7], [6, 0, 9, 8, 3], [3, 1, 11, 7, 0]];
        let selected = [17u32, 9, 32];
        let patch = |source| TerrainPatchGpu {
            source: [source, 0, 2, 2],
            ..Default::default()
        };
        let read = |patches: &[TerrainPatchGpu]| {
            summarize(
                bytemuck::bytes_of(&args),
                bytemuck::bytes_of(&selected),
                patches,
            )
        };
        let stats = read(&[patch(2), patch(0)]).unwrap();
        assert_eq!(stats.triangle_argument_slots, 3);
        assert_eq!(stats.nonempty_triangle_commands, 2);
        assert_eq!(stats.instanced_triangle_indices, 27);
        assert_eq!(stats.terrain_patches_by_level, [0, 1, 1]);
        assert_eq!(stats.terrain_patches_by_seam_mask[..2], [1, 1]);
        assert!(read(&[patch(3)]).is_err());
    }
}
