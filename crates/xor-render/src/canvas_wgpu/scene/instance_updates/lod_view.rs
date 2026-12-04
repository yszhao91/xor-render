//! LOD纯计划读取获准实例写后的色调；只访问k条draw记录，不复制/扫描N来源。
use super::{DeltaInstancePlan, FullInstancePlan};
use crate::canvas_wgpu::scene::mesh::{SceneInstance, SceneMesh, edge_tone};

impl FullInstancePlan {
    /// 同次获准写一次计算共享色调和高亮；Count不能借旧mesh状态决定本帧消费者。
    pub(in crate::canvas_wgpu::scene) fn future_edge_state(&self, mesh: &SceneMesh) -> [bool; 2] {
        edge_state(future_edge_tones(mesh, &self.changes.writes))
    }
}

impl DeltaInstancePlan {
    /// 只访问k条去重写；选择/悬停末值与提交后的edge_tones完全一致。
    pub(in crate::canvas_wgpu::scene) fn future_edge_state(&self, mesh: &SceneMesh) -> [bool; 2] {
        edge_state(future_edge_tones(mesh, &self.changes.writes))
    }
}

fn future_edge_tones(mesh: &SceneMesh, writes: &[(u32, SceneInstance)]) -> [u32; 3] {
    let mut tones = mesh.edge_tones;
    // InstanceChanges已经固定同版本、合法且去重的绘制槽；与replace_instance条件完全相同。
    for (draw, next) in writes {
        let draw = *draw as usize;
        if mesh.instance_objects[draw].is_some() {
            let previous = edge_tone(&mesh.instances[draw]);
            let next = edge_tone(next);
            if previous != next {
                tones[previous] -= 1;
                tones[next] += 1;
            }
        }
    }
    tones
}

fn edge_state(tones: [u32; 3]) -> [bool; 2] {
    [
        tones.iter().filter(|count| **count > 0).count() <= 1,
        tones[1] != 0 || tones[2] != 0,
    ]
}

#[cfg(test)]
mod tests;
