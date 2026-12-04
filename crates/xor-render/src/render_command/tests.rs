//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn encoder_begins_and_ends() {
    let mut encoder = RenderCommandEncoder::new();
    assert!(!encoder.is_recording());

    encoder.begin();
    assert!(encoder.is_recording());

    let commands = encoder.end();
    assert!(!encoder.is_recording());
    assert_eq!(commands.len(), 0);
}

#[test]
fn encoder_records_set_pipeline() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    let pipeline = PipelineStateId::new(1);
    encoder.set_pipeline(pipeline);

    assert_eq!(encoder.current_pipeline(), Some(pipeline));
    assert_eq!(encoder.command_count(), 1);
}

#[test]
fn encoder_records_set_vertex_buffer() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    let buffer = BufferHandle::new(1);
    encoder.set_vertex_buffer(0, buffer, 0);

    assert_eq!(encoder.command_count(), 1);
}

#[test]
fn encoder_records_set_index_buffer() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    let buffer = BufferHandle::new(1);
    encoder.set_index_buffer(buffer, 0, IndexFormat::Uint32);

    assert_eq!(encoder.command_count(), 1);
}

#[test]
fn encoder_records_draw() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    encoder.draw(3, 1, 0, 0);

    assert_eq!(encoder.command_count(), 1);
}

#[test]
fn encoder_records_draw_indexed() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    encoder.draw_indexed(6, 1, 0, 0, 0);

    assert_eq!(encoder.command_count(), 1);
}

#[test]
fn encoder_records_set_viewport() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    encoder.set_viewport(0.0, 0.0, 800.0, 600.0, 0.0, 1.0);

    assert_eq!(encoder.command_count(), 1);
}

#[test]
fn encoder_records_set_scissor() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    encoder.set_scissor(0, 0, 800, 600);

    assert_eq!(encoder.command_count(), 1);
}

#[test]
fn encoder_ignores_commands_when_not_recording() {
    let mut encoder = RenderCommandEncoder::new();

    encoder.draw(3, 1, 0, 0);
    assert_eq!(encoder.command_count(), 0);
}

#[test]
fn encoder_clears_commands() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    encoder.draw(3, 1, 0, 0);
    encoder.clear();

    assert_eq!(encoder.command_count(), 0);
    assert_eq!(encoder.current_pipeline(), None);
}

#[test]
fn encoder_records_multiple_commands() {
    let mut encoder = RenderCommandEncoder::new();
    encoder.begin();

    let pipeline = PipelineStateId::new(1);
    encoder.set_pipeline(pipeline);

    let buffer = BufferHandle::new(1);
    encoder.set_vertex_buffer(0, buffer, 0);

    encoder.set_viewport(0.0, 0.0, 800.0, 600.0, 0.0, 1.0);
    encoder.draw(3, 1, 0, 0);

    assert_eq!(encoder.command_count(), 4);

    let commands = encoder.end();
    assert_eq!(commands.len(), 4);
}
