//! 按连续绘制段统计真实管线调用。仅用于显式开发采集，不重排调用，不阻塞提交。
//! 片元调用含导数辅助通道，因此与最终像素数的比值不能直接解读为可见层数。
use super::super::super::uploads::FrameUploads;
use wgpu::PipelineStatisticsTypes as Counter;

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
        })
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
        if self.open && self.groups.last() == Some(&family) {
            return;
        }
        self.close(p);
        if self.groups.len() >= ROWS as usize {
            self.overflow = true;
            return;
        }
        p.begin_pipeline_statistics_query(&self.queries, self.groups.len() as u32);
        self.groups.push(family);
        self.open = true;
    }

    pub(in crate::canvas_wgpu::scene) fn close(&mut self, p: &mut wgpu::RenderPass<'_>) {
        if self.open {
            p.end_pipeline_statistics_query();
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
        } = self;
        assert!(!open);
        if overflow || groups.is_empty() {
            eprintln!("[RasterStats] frame={frame} pass={pass} unavailable overflow={overflow}");
            return;
        }
        let size = groups.len() as u64 * STRIDE;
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
        encoder.resolve_query_set(&queries, 0..groups.len() as u32, &resolve, 0);
        encoder.copy_buffer_to_buffer(&resolve, 0, &read, 0, size);
        let mapped = read.clone();
        encoder.map_buffer_on_submit(&read, wgpu::MapMode::Read, .., move |result| {
            if let Err(e) = result {
                eprintln!("[RasterStats] frame={frame} pass={pass} map_error={e}");
                return;
            }
            let bytes = mapped.slice(..).get_mapped_range();
            let mut sums = [[0u64; 4]; 3];
            for (&group, row) in groups.iter().zip(bytes.as_chunks::<{ STRIDE as usize }>().0) {
                for (total, cell) in sums[group].iter_mut().zip(row.as_chunks::<8>().0) {
                    *total += u64::from_ne_bytes(*cell);
                }
            }
            drop(bytes);
            mapped.unmap();
            for (kind, [vs, primitives, rasterized, fs]) in
                ["wind", "terrain", "other"].into_iter().zip(sums)
            {
                eprintln!("[RasterStats] frame={frame} pass={pass} kind={kind} vs={vs} primitives={primitives} rasterized={rasterized} fs={fs}{scope}");
            }
        });
    }
}
