//! 按连续绘制段统计真实管线调用。仅用于显式开发采集，不重排调用，不阻塞提交。
//! 片元调用含导数辅助通道，因此与最终像素数的比值不能直接解读为可见层数。
use super::super::super::uploads::FrameUploads;
use wgpu::PipelineStatisticsTypes as Counter;

fn detailed() -> bool {
    static FLAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FLAG.get_or_init(|| std::env::var("XOR_RENDER_SURFACE_COUNTERS").as_deref() == Ok("1"))
}
const ROWS: u32 = wgpu::QUERY_SET_MAX_QUERIES;
const STRIDE: u64 = 4 * 8;

pub(in crate::canvas_wgpu::scene) struct RasterStudy {
    device: wgpu::Device,
    queries: wgpu::QuerySet,
    frame: u64,
    pass: &'static str,
    scope: String,
    groups: Vec<usize>,
    open: bool,
    overflow: bool,
    period: Option<f32>,
}
impl RasterStudy {
    pub(in crate::canvas_wgpu::scene) fn new(
        uploads: &FrameUploads<'_>,
        completed: u64,
        pass: &'static str,
    ) -> Option<Self> {
        let frame = completed + 1;
        if !frame.is_multiple_of(32) {
            return None;
        }
        let device = uploads.statistics_device();
        if !device
            .features()
            .contains(wgpu::Features::PIPELINE_STATISTICS_QUERY)
            || std::env::var_os("XOR_RENDER_RASTER_STATS").is_none_or(|v| v != "1")
        {
            return None;
        }
        let counters = Counter::VERTEX_SHADER_INVOCATIONS
            | Counter::CLIPPER_INVOCATIONS
            | Counter::CLIPPER_PRIMITIVES_OUT
            | Counter::FRAGMENT_SHADER_INVOCATIONS;
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("Xor opaque raster statistics"),
            ty: wgpu::QueryType::PipelineStatistics(counters),
            count: ROWS,
        });
        Some(Self {
            device: device.clone(),
            queries,
            frame,
            pass,
            scope: String::new(),
            groups: Vec::new(),
            open: false,
            overflow: false,
            period: None,
        })
    }

    /// 开发设备显式启用时以段内时间戳替代管线计数器，不改变调用顺序。
    pub(in crate::canvas_wgpu::scene) fn surface(
        uploads: &FrameUploads<'_>,
        completed: u64,
        period: f32,
    ) -> Option<Self> {
        let device = uploads.statistics_device();
        let pass = "ScreenSurface";
        if !device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES)
            || std::env::var_os("XOR_RENDER_SURFACE_COST").is_none()
        {
            return Self::new(uploads, completed, pass);
        }
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("Xor surface clock"),
            ty: wgpu::QueryType::Timestamp,
            count: ROWS,
        });
        Some(Self {
            device: device.clone(),
            queries,
            frame: completed + 1,
            pass,
            scope: String::new(),
            groups: Vec::new(),
            open: false,
            overflow: false,
            period: Some(period),
        })
    }

    pub(in crate::canvas_wgpu::scene) fn finish_surface(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        compact_calls: usize,
        replay_bins: u32,
        record_ids: bool,
    ) {
        if compact_calls > 0 {
            eprintln!("[WindMaterial] compact_calls={compact_calls}");
        }
        if replay_bins > 0 {
            eprintln!("[WindReplayDraw] record={record_ids} bins={replay_bins}");
        }
        self.close(pass);
    }
    pub(in crate::canvas_wgpu::scene) fn surface_segment(
        &mut self,
        p: &mut wgpu::RenderPass<'_>,
        phase: i32,
        wind: bool,
        terrain: bool,
    ) {
        // 保持旧统计接口。逐阶段采集不能把深度预写计入植被材质。
        if phase != 1 && (self.period.is_some() || detailed()) {
            self.begin(p, if phase == 0 { 3 } else { 4 })
        } else {
            self.select(p, wind, terrain)
        }
    }

    /// 异步读回可能乱序。把层和裁剪域直接带到读回回调，不按日志顺序拼接。
    pub(in crate::canvas_wgpu::scene) fn shadow_scope(
        mut self,
        family: u32,
        layer: u32,
        [x, y, w, h]: [u32; 4],
    ) -> Self {
        self.scope = format!(" family={family} layer={layer} rect={x},{y},{w},{h}");
        self
    }

    pub(in crate::canvas_wgpu::scene) fn select(
        &mut self,
        p: &mut wgpu::RenderPass<'_>,
        wind: bool,
        terrain: bool,
    ) {
        let family = if wind {
            0
        } else if terrain {
            1
        } else {
            2
        };
        self.begin(p, family);
    }

    /// 预写在主图着色之外单独查询，不能把二次提交的顶点和片元漏出工作量报表。
    pub(in crate::canvas_wgpu::scene) fn clustered_depth(&mut self, p: &mut wgpu::RenderPass<'_>) {
        self.begin(p, 3);
    }

    fn begin(&mut self, p: &mut wgpu::RenderPass<'_>, family: usize) {
        if self.open && self.groups.last() == Some(&family) {
            return;
        }
        self.close(p);
        if self.groups.len() >= ROWS as usize / if self.period.is_some() { 2 } else { 1 } {
            self.overflow = true;
            return;
        }
        let index = self.groups.len() as u32;
        if self.period.is_some() {
            p.write_timestamp(&self.queries, index * 2);
        } else {
            p.begin_pipeline_statistics_query(&self.queries, index);
        }
        self.groups.push(family);
        self.open = true;
    }

    pub(in crate::canvas_wgpu::scene) fn close(&mut self, p: &mut wgpu::RenderPass<'_>) {
        if self.open {
            if self.period.is_some() {
                p.write_timestamp(&self.queries, self.groups.len() as u32 * 2 - 1);
            } else {
                p.end_pipeline_statistics_query();
            }
            self.open = false;
        }
    }

    pub(in crate::canvas_wgpu::scene) fn finish(self, encoder: &mut wgpu::CommandEncoder) {
        let Self {
            device,
            queries,
            frame,
            pass,
            scope,
            groups,
            overflow,
            open,
            period,
        } = self;
        assert!(!open);
        if overflow || groups.is_empty() {
            eprintln!("[RasterStats] frame={frame} pass={pass} unavailable overflow={overflow}");
            return;
        }
        let size = groups.len() as u64 * if period.is_some() { 16 } else { STRIDE };
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Xor raster statistics transfer"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let resolve = buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC);
        let read = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        encoder.resolve_query_set(
            &queries,
            0..groups.len() as u32 * if period.is_some() { 2 } else { 1 },
            &resolve,
            0,
        );
        encoder.copy_buffer_to_buffer(&resolve, 0, &read, 0, size);
        let mapped = read.clone();
        encoder.map_buffer_on_submit(&read, wgpu::MapMode::Read, .., move |result| {
            if let Err(e) = result {
                eprintln!("[RasterStats] frame={frame} pass={pass} map_error={e}");
                return;
            }
            let bytes = mapped.slice(..).get_mapped_range();
            if let Some(ns) = period {
                let sample = durations(&groups, &bytes, ns);
                drop(bytes);
                mapped.unmap();
                if let Some([wind, terrain, other, depth, glass]) = sample {
                    eprintln!("[SurfaceClock] frame={frame} segments={} wind_ns={wind:.1} terrain_ns={terrain:.1} other_ns={other:.1} depth_ns={depth:.1} glass_ns={glass:.1}", groups.len());
                } else {
                    eprintln!("[SurfaceClock] frame={frame} unavailable");
                }
                return;
            }
            let mut sums = [[0u64; 4]; 5];
            for (&group, row) in groups.iter().zip(bytes.as_chunks::<{ STRIDE as usize }>().0) {
                for (total, cell) in sums[group].iter_mut().zip(row.as_chunks::<8>().0) {
                    *total += u64::from_ne_bytes(*cell);
                }
            }
            drop(bytes);
            mapped.unmap();
            let kinds = if pass == "ScreenSurface" && detailed() {
                5
            } else if pass == "HdrForward" && groups.contains(&3) {
                4
            } else {
                3
            };
            for (kind, [vs, primitives, rasterized, fs]) in ["wind", "terrain", "other", "depth", "glass"]
                .into_iter().zip(sums).take(kinds)
            {
                eprintln!("[RasterStats] frame={frame} pass={pass} kind={kind} vs={vs} primitives={primitives} rasterized={rasterized} fs={fs}{scope}");
            }
        });
    }
}

// 通道内不同段允许流水交叠，按原顺序分别取差，不使用相邻段的边界推算。
fn durations(groups: &[usize], bytes: &[u8], ns: f32) -> Option<[f64; 5]> {
    if !ns.is_finite() || ns <= 0.0 || groups.is_empty() || bytes.len() != groups.len() * 16 {
        return None;
    }
    let mut out = [0.; 5];
    for (&group, row) in groups.iter().zip(bytes.as_chunks::<16>().0) {
        let a = u64::from_le_bytes(row[..8].try_into().ok()?);
        let b = u64::from_le_bytes(row[8..].try_into().ok()?);
        *out.get_mut(group)? += b.checked_sub(a)? as f64 * f64::from(ns);
    }
    (out != [0.; 5]).then_some(out)
}
#[test]
fn clock_preserves_interleaved_groups_and_rejects_invalid_samples() {
    let b: Vec<_> = [2u64, 8, 6, 12, 10, 12, 15, 25]
        .into_iter()
        .flat_map(u64::to_le_bytes)
        .collect();
    assert_eq!(
        durations(&[0, 1, 0, 3], &b, 0.5),
        Some([4., 3., 0., 5., 0.])
    );
    assert!(durations(&[1], &b[8..24], 1.).is_none());
    assert!(durations(&[1], &b, 1.).is_none());
    assert!(durations(&[1], &b[..16], 0.).is_none());
}
