use std::collections::HashMap;

/// GPU query for timing measurements
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GpuQueryId(u64);

impl GpuQueryId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }
}

/// Render statistics
#[derive(Debug, Clone, Default)]
pub struct RenderStats {
    pub draw_calls: u32,
    pub triangles: u32,
    pub vertices: u32,
    pub texture_bindings: u32,
    pub buffer_bindings: u32,
    pub pipeline_switches: u32,
}

impl RenderStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn add_draw_call(&mut self, vertices: u32, triangles: u32) {
        self.draw_calls += 1;
        self.vertices += vertices;
        self.triangles += triangles;
    }

    pub fn add_texture_binding(&mut self) {
        self.texture_bindings += 1;
    }

    pub fn add_buffer_binding(&mut self) {
        self.buffer_bindings += 1;
    }

    pub fn add_pipeline_switch(&mut self) {
        self.pipeline_switches += 1;
    }
}

/// GPU marker for profiling sections
#[derive(Debug, Clone)]
pub struct GpuMarker {
    pub name: String,
    pub query_id: GpuQueryId,
    pub start_time: f64,
    pub end_time: Option<f64>,
}

impl GpuMarker {
    pub fn new(name: impl Into<String>, query_id: GpuQueryId) -> Self {
        Self {
            name: name.into(),
            query_id,
            start_time: 0.0,
            end_time: None,
        }
    }

    pub fn duration(&self) -> Option<f64> {
        self.end_time.map(|end| end - self.start_time)
    }

    pub fn is_complete(&self) -> bool {
        self.end_time.is_some()
    }
}

/// GPU performance report
#[derive(Debug, Clone)]
pub struct GpuReport {
    pub frame_time: f64,
    pub markers: Vec<GpuMarker>,
    pub stats: RenderStats,
}

impl GpuReport {
    pub fn new() -> Self {
        Self {
            frame_time: 0.0,
            markers: Vec::new(),
            stats: RenderStats::new(),
        }
    }

    pub fn total_marker_time(&self) -> f64 {
        self.markers.iter().filter_map(|m| m.duration()).sum()
    }

    pub fn find_marker(&self, name: &str) -> Option<&GpuMarker> {
        self.markers.iter().find(|m| m.name == name)
    }
}

impl Default for GpuReport {
    fn default() -> Self {
        Self::new()
    }
}

/// GPU profiler for performance analysis
#[derive(Debug)]
pub struct GpuProfiler {
    next_query_id: u64,
    active_markers: HashMap<GpuQueryId, GpuMarker>,
    completed_markers: Vec<GpuMarker>,
    stats: RenderStats,
    frame_start_time: f64,
}

impl GpuProfiler {
    pub fn new() -> Self {
        Self {
            next_query_id: 0,
            active_markers: HashMap::new(),
            completed_markers: Vec::new(),
            stats: RenderStats::new(),
            frame_start_time: 0.0,
        }
    }

    pub fn begin_frame(&mut self) {
        self.frame_start_time = 0.0;
        self.active_markers.clear();
        self.completed_markers.clear();
        self.stats.reset();
    }

    pub fn begin_marker(&mut self, name: impl Into<String>) -> GpuQueryId {
        let query_id = GpuQueryId::new(self.next_query_id);
        self.next_query_id += 1;

        let marker = GpuMarker::new(name, query_id);
        self.active_markers.insert(query_id, marker);
        query_id
    }

    pub fn end_marker(&mut self, query_id: GpuQueryId, end_time: f64) {
        if let Some(mut marker) = self.active_markers.remove(&query_id) {
            marker.end_time = Some(end_time);
            self.completed_markers.push(marker);
        }
    }

    pub fn record_draw_call(&mut self, vertices: u32, triangles: u32) {
        self.stats.add_draw_call(vertices, triangles);
    }

    pub fn record_texture_binding(&mut self) {
        self.stats.add_texture_binding();
    }

    pub fn record_buffer_binding(&mut self) {
        self.stats.add_buffer_binding();
    }

    pub fn record_pipeline_switch(&mut self) {
        self.stats.add_pipeline_switch();
    }

    pub fn generate_report(&self, frame_time: f64) -> GpuReport {
        GpuReport {
            frame_time,
            markers: self.completed_markers.clone(),
            stats: self.stats.clone(),
        }
    }

    pub fn stats(&self) -> &RenderStats {
        &self.stats
    }

    pub fn active_marker_count(&self) -> usize {
        self.active_markers.len()
    }

    pub fn completed_marker_count(&self) -> usize {
        self.completed_markers.len()
    }
}

impl Default for GpuProfiler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
