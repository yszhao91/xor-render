//! 仅Rust测试的真实访问计数；生产无字段、原子计数、时钟或观测分支。
use std::cell::Cell;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::interaction) struct Work {
    pub coverage_objects: usize,
    pub surface_objects: usize,
    pub triangles: usize,
}
thread_local! {
    static COUNTS: Cell<Work> = const { Cell::new(Work {
        coverage_objects: 0, surface_objects: 0, triangles: 0,
    }) };
}
fn record(update: impl FnOnce(&mut Work)) {
    COUNTS.with(|cell| {
        let mut value = cell.get();
        update(&mut value);
        cell.set(value);
    });
}
pub(in crate::canvas_wgpu::interaction) fn coverage_object() {
    record(|value| value.coverage_objects += 1);
}
pub(in crate::canvas_wgpu::interaction) fn surface_object() {
    record(|value| value.surface_objects += 1);
}
pub(in crate::canvas_wgpu::interaction) fn triangle() {
    record(|value| value.triangles += 1);
}
pub(in crate::canvas_wgpu::interaction) fn reset() {
    COUNTS.with(|cell| cell.set(Work::default()));
}
pub(in crate::canvas_wgpu::interaction) fn snapshot() -> Work {
    COUNTS.with(Cell::get)
}
