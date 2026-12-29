//! 冷诊断直接读已提交的GPU逐视口LOD参数；窗口逐帧路径不分配、不触发映射。
use super::terrain::catalog::TerrainPatchGpu;
use crate::canvas_wgpu::WgpuCanvasRenderer;
use std::time::Duration;
use wgpu::util::DrawIndexedIndirectArgs;

/// 原LOD三角命令区的统计。光栅通道重放、阴影、线框与片元覆盖另计。
#[derive(Debug, Default, serde::Serialize)]
pub struct LodSubmissionStats {
    /// 指明数据来自普通可见性还是网格选层。只统计 GPU 生成的几何目录一次。
    pub mesh_lod: bool,
    pub instanced_triangles: u64,
    pub triangle_argument_slots: u32,
    /// 间接命令中实例总数，按物理片段计，不能当作唯一对象数。
    pub indexed_instances: u64,
    pub multi_instance_commands: u32,
    pub peak_instances_per_command: u32,
    /// 地形、风动、其他三类的源引用、组数及实际非空命令和实例。
    pub source_references: [u64; 3],
    pub base_batches: [u32; 3],
    pub live_commands: [u32; 3],
    pub live_instances: [u64; 3],
    /// 同页兼容段数、因页切分的相邻边界以及因状态切分的相邻边界。
    pub surface_runs: u32,
    pub page_breaks: u32,
    pub state_breaks: u32,
    /// 已验证为视图外的子块，仍参加接缝求解。
    pub terrain_outside: u32,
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
        let (selected, lease, source_count) = lod.temporal_selected();
        self.read_geometry(
            view,
            lod.draw_count_args(),
            lod.bin_count(),
            Some((selected, lease, source_count)),
        )
    }

    /// 最后一帧提交后按实际目录显式采样。调用者传入已参与主图的视口，不阻塞交互热帧。
    pub fn read_submitted_geometry(
        &self,
        view: usize,
    ) -> Result<Option<LodSubmissionStats>, String> {
        let scene = &self.scene;
        if scene.lod_enabled {
            return self.read_submitted_lod(view);
        }
        if view >= super::MAX_VIEWPORTS {
            return Err("可见性视口槽越界".into());
        }
        let Some(owner) = scene.visibility.as_ref().and_then(|v| v.scene.as_ref()) else {
            return Ok(None);
        };
        if scene.mesh.base_bins.is_empty()
            || scene.diagnostics.work.indirect_indexed_draw_calls == 0
        {
            return Ok(None);
        }
        self.read_geometry(
            view,
            owner.draw_count_args(),
            scene.mesh.base_bins.len() as u32,
            None,
        )
    }

    fn read_geometry(
        &self,
        view: usize,
        (args, args_lease): (
            &wgpu::Buffer,
            &crate::canvas_wgpu::resource_budget::ResourceLease,
        ),
        count: u32,
        selection: Option<(
            &wgpu::Buffer,
            &crate::canvas_wgpu::resource_budget::ResourceLease,
            u32,
        )>,
    ) -> Result<Option<LodSubmissionStats>, String> {
        let scene = &self.scene;
        let context = self.gpu_context.as_ref().ok_or("间接绘制诊断缺少GPU设备")?;
        let device = context.device();
        let args_bytes = u64::from(count) * size_of::<DrawIndexedIndirectArgs>() as u64;
        let selected_bytes = selection.map_or(0, |(_, _, n)| u64::from(n) * 4);
        let total = args_bytes + selected_bytes;
        if args_bytes == 0
            || (selection.is_some() && selected_bytes == 0)
            || total > device.limits().max_buffer_size
        {
            return Err("间接绘制诊断缓冲尺寸无效或超过设备上限".into());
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
        if let Some((selected, _, _)) = selection {
            encoder.copy_buffer_to_buffer(
                selected,
                view as u64 * selected_bytes,
                &readback,
                args_bytes,
                selected_bytes,
            );
        }
        let (tx, rx) = std::sync::mpsc::channel();
        encoder.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        let owners = (
            args_lease.clone(),
            selection.map(|(_, lease, _)| lease.clone()),
            lease.clone(),
        );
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
        let patches = if selection.is_some() {
            &scene.mesh.terrain.rows[..]
        } else {
            &[]
        };
        let stats = summarize(args, selected, patches).and_then(|mut stats| {
            stats.mesh_lod = selection.is_some();
            stats.classify(&scene.mesh, args)?;
            Ok(stats)
        });
        drop(mapped);
        readback.unmap();
        stats.map(Some)
    }
}

impl LodSubmissionStats {
    // 诊断只遍历已提交的同版 CPU 目录，不在实时帧产生额外读回。
    fn classify(&mut self, mesh: &super::mesh::SceneMesh, args: &[u8]) -> Result<(), String> {
        let slots = if self.mesh_lod {
            mesh.lod.bins.len()
        } else {
            mesh.base_bins.len()
        };
        if slots != self.triangle_argument_slots as usize {
            return Err("CPU 与 GPU 的 LOD 目录不同步".into());
        }
        let class = |index: usize| {
            let batch = &mesh.batches[index];
            if batch.terrain_patch_bounds.is_some() {
                0
            } else if batch.wind_recipe.is_some() {
                1
            } else {
                2
            }
        };
        for (i, batch) in mesh.batches.iter().enumerate() {
            self.source_references[class(i)] += batch.instances.len() as u64;
            self.base_batches[class(i)] += 1;
        }
        for (i, arg) in args
            .chunks_exact(size_of::<DrawIndexedIndirectArgs>())
            .enumerate()
        {
            let k = class(if self.mesh_lod {
                mesh.lod.bins[i].base_batch
            } else {
                mesh.base_bins[i].base_batch
            } as usize);
            let count = word(&arg[4..]);
            if word(arg) != 0 && count != 0 {
                self.live_commands[k] += 1;
                self.live_instances[k] += u64::from(count);
            }
        }
        let runs = if self.mesh_lod {
            &mesh.indirect_runs.lod.surface
        } else {
            &mesh.indirect_runs.visible.surface
        };
        self.surface_runs = runs.len() as u32;
        for pair in runs.windows(2) {
            if pair[0].bins.end != pair[1].bins.start {
                continue;
            }
            if pair[0].page != pair[1].page {
                self.page_breaks += 1;
            } else {
                self.state_breaks += 1;
            }
        }
        Ok(())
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
            stats.indexed_instances += u64::from(command.instance_count);
            stats.multi_instance_commands += u32::from(command.instance_count > 1);
            stats.peak_instances_per_command =
                stats.peak_instances_per_command.max(command.instance_count);
            stats.instanced_triangle_indices = stats
                .instanced_triangle_indices
                .checked_add(work)
                .ok_or("LOD实际索引数溢出")?;
        }
    }
    stats.instanced_triangles = stats.instanced_triangle_indices / 3;
    for row in patches {
        let offset = row.source[0] as usize * 4;
        let choice = word(
            selected
                .get(offset..offset + 4)
                .ok_or("地形patch缺少实际GPU选层")?,
        );
        stats.terrain_outside += choice >> 31;
        let choice = choice & 0x7fff_ffff;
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
mod tests;
