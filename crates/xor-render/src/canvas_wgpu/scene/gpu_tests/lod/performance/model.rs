//! 固定样本模型；错误占据原位置，禁止筛掉失败或把无查询记作零。
use super::*;

pub(super) const EXTENT: [u32; 2] = [1024, 1024];
pub(super) const BLOCKS: usize = 16;
pub(super) const WARMUP: usize = 4;
pub(super) const STABLE: usize = 8;

#[derive(Clone, Copy, serde::Serialize)]
pub(super) struct Case {
    pub label: &'static str,
    pub cells: u32,
    pub sources: u32,
    pub near_percent: u32,
    pub culled_percent: u32,
}

pub(super) const CASES: [Case; 4] = [
    Case {
        label: "small-1024-balanced",
        cells: 2,
        sources: 1024,
        near_percent: 50,
        culled_percent: 0,
    },
    Case {
        label: "small-10000-far",
        cells: 2,
        sources: 10000,
        near_percent: 10,
        culled_percent: 0,
    },
    Case {
        label: "dense-128-balanced",
        cells: 32,
        sources: 128,
        near_percent: 50,
        culled_percent: 0,
    },
    Case {
        label: "dense-1024-mixed-cull",
        cells: 32,
        sources: 1024,
        near_percent: 10,
        culled_percent: 25,
    },
];

impl Case {
    pub fn near(self) -> u32 {
        self.sources * self.near_percent / 100
    }
    pub fn outside(self) -> u32 {
        self.sources * self.culled_percent / 100
    }
    pub fn visible(self) -> u32 {
        self.sources - self.outside()
    }
    pub fn level(self, source: u32) -> u32 {
        u32::from(source >= self.near() && source < self.visible())
    }
}

#[derive(serde::Serialize)]
pub(super) struct Frame {
    pub diagnostics: ProductionFrameDiagnostics,
    pub render_cpu_ns: u128,
    pub submit_poll_cpu_ns: u128,
    pub completed_callback: bool,
    pub lod_active_views: [bool; 16],
    pub gpu_samples: Vec<GpuFrameTiming>,
    pub coverage: GpuTimingCoverage,
    pub upload_gpu_samples: Vec<GpuFrameTiming>,
    pub upload_coverage: GpuTimingCoverage,
}

#[derive(serde::Serialize)]
pub(super) struct Observation {
    pub frame: Option<Frame>,
    pub error: Option<String>,
}

#[derive(serde::Serialize)]
pub(super) struct Sample {
    pub label: String,
    pub case: Case,
    pub block: usize,
    pub slot: usize,
    pub lod_enabled: bool,
    pub timestamps_requested: bool,
    pub fixture_identity: String,
    pub constructor_cpu_ns: u128,
    pub input_cpu_ns: u128,
    pub cold: Observation,
    pub warmup: Vec<Observation>,
    pub stable: Vec<Observation>,
    pub geometry: Option<geometry::Facts>,
    pub failures: Vec<String>,
}
