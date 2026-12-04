//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_render_stats_creation() {
    let stats = RenderStats::new();
    assert_eq!(stats.draw_calls, 0);
    assert_eq!(stats.triangles, 0);
}

#[test]
fn test_render_stats_add_draw_call() {
    let mut stats = RenderStats::new();
    stats.add_draw_call(100, 50);
    assert_eq!(stats.draw_calls, 1);
    assert_eq!(stats.vertices, 100);
    assert_eq!(stats.triangles, 50);
}

#[test]
fn test_render_stats_reset() {
    let mut stats = RenderStats::new();
    stats.add_draw_call(100, 50);
    stats.reset();
    assert_eq!(stats.draw_calls, 0);
}

#[test]
fn test_gpu_marker_creation() {
    let query_id = GpuQueryId::new(1);
    let marker = GpuMarker::new("test", query_id);
    assert_eq!(marker.name, "test");
    assert!(!marker.is_complete());
}

#[test]
fn test_gpu_marker_duration() {
    let query_id = GpuQueryId::new(1);
    let mut marker = GpuMarker::new("test", query_id);
    marker.start_time = 1.0;
    marker.end_time = Some(3.0);
    assert_eq!(marker.duration(), Some(2.0));
}

#[test]
fn test_gpu_profiler_creation() {
    let profiler = GpuProfiler::new();
    assert_eq!(profiler.active_marker_count(), 0);
    assert_eq!(profiler.completed_marker_count(), 0);
}

#[test]
fn test_gpu_profiler_begin_frame() {
    let mut profiler = GpuProfiler::new();
    profiler.begin_marker("test");
    profiler.begin_frame();
    assert_eq!(profiler.active_marker_count(), 0);
}

#[test]
fn test_gpu_profiler_markers() {
    let mut profiler = GpuProfiler::new();
    let query_id = profiler.begin_marker("test");
    assert_eq!(profiler.active_marker_count(), 1);

    profiler.end_marker(query_id, 1.0);
    assert_eq!(profiler.active_marker_count(), 0);
    assert_eq!(profiler.completed_marker_count(), 1);
}

#[test]
fn test_gpu_profiler_stats() {
    let mut profiler = GpuProfiler::new();
    profiler.record_draw_call(100, 50);
    profiler.record_texture_binding();

    assert_eq!(profiler.stats().draw_calls, 1);
    assert_eq!(profiler.stats().texture_bindings, 1);
}

#[test]
fn test_gpu_report_generation() {
    let mut profiler = GpuProfiler::new();
    let query_id = profiler.begin_marker("test");
    profiler.end_marker(query_id, 1.0);
    profiler.record_draw_call(100, 50);

    let report = profiler.generate_report(16.6);
    assert_eq!(report.frame_time, 16.6);
    assert_eq!(report.markers.len(), 1);
    assert_eq!(report.stats.draw_calls, 1);
}

#[test]
fn test_gpu_report_find_marker() {
    let mut profiler = GpuProfiler::new();
    let query_id = profiler.begin_marker("test_marker");
    profiler.end_marker(query_id, 1.0);

    let report = profiler.generate_report(16.6);
    assert!(report.find_marker("test_marker").is_some());
    assert!(report.find_marker("nonexistent").is_none());
}
