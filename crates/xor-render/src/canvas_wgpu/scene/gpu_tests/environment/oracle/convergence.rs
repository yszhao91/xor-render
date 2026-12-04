//! 全 LUT 的两阶独立积分缓存；真实 CPU 时间与格点数量均保留。
use super::{dfg_at, dfg_row, Grid};
use std::sync::OnceLock;
use web_time::Instant;

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) struct DfgTable {
    pub coarse: Vec<[f64; 2]>,
    pub fine: Vec<[f64; 2]>,
    pub max_convergence: f64,
    pub rmse_convergence: f64,
    pub elapsed_seconds: f64,
    pub vector_capacity_bytes: usize,
    pub coarse_directions: Vec<u32>,
    pub fine_directions: Vec<u32>,
    pub process_working_set_before: Option<u64>,
    pub process_working_set_after: Option<u64>,
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn dfg_table() -> &'static DfgTable {
    static TABLE: OnceLock<DfgTable> = OnceLock::new();
    TABLE.get_or_init(|| {
        let process_working_set_before = working_set();
        let start = Instant::now();
        let mut coarse = Vec::with_capacity(128 * 128);
        let mut fine = Vec::with_capacity(128 * 128);
        for row in 0..128 {
            let roughness = 0.04 + 0.96 * (f64::from(row) + 0.5) / 128.0;
            coarse.extend(dfg_row(roughness, 128, Grid::COARSE));
            fine.extend(dfg_row(roughness, 128, Grid::FINE));
        }
        let mut coarse_directions = vec![Grid::COARSE.directions() as u32; 128 * 128];
        let mut fine_directions = vec![Grid::FINE.directions() as u32; 128 * 128];
        // 阶梯在首轮GPU之前冻结；最高阶仍不满足收敛门槛就失败，不放宽阈值。
        for point in 0..128 * 128 {
            let nv = ((point % 128) as f64 + 0.5) / 128.0;
            let roughness = 0.04 + 0.96 * ((point / 128) as f64 + 0.5) / 128.0;
            for next in [
                Grid {
                    polar: 1024,
                    azimuth: 512,
                },
                Grid {
                    polar: 2048,
                    azimuth: 512,
                },
            ] {
                if (0..2).all(|i| (coarse[point][i] - fine[point][i]).abs() <= 0.0025) {
                    break;
                }
                coarse[point] = fine[point];
                coarse_directions[point] = fine_directions[point];
                fine[point] = dfg_at(nv, roughness, next);
                fine_directions[point] = next.directions() as u32;
            }
        }
        let mut maximum = 0.0_f64;
        let mut squared = 0.0;
        for (coarse, fine) in coarse.iter().zip(&fine) {
            for i in 0..2 {
                let error = (coarse[i] - fine[i]).abs();
                maximum = maximum.max(error);
                squared += error * error;
            }
        }
        let elapsed_seconds = start.elapsed().as_secs_f64();
        let process_working_set_after = working_set();
        DfgTable {
            max_convergence: maximum,
            rmse_convergence: (squared / (128.0 * 128.0 * 2.0)).sqrt(),
            elapsed_seconds,
            vector_capacity_bytes: (coarse.capacity() + fine.capacity())
                * std::mem::size_of::<[f64; 2]>()
                + (coarse_directions.capacity() + fine_directions.capacity())
                    * std::mem::size_of::<u32>(),
            coarse,
            fine,
            coarse_directions,
            fine_directions,
            process_working_set_before,
            process_working_set_after,
        }
    })
}

/// Windows进程实际WorkingSet端点；不能称为峰值或分配器物理字节。
fn working_set() -> Option<u64> {
    if !cfg!(windows) {
        return None;
    }
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-Process -Id $env:XOR_E36_RSS_PID).WorkingSet64",
        ])
        .env("XOR_E36_RSS_PID", std::process::id().to_string())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()?.trim().parse().ok()
}
