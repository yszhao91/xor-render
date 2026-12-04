//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

/// 创建单位变换矩阵
fn identity_transform() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

#[test]
fn test_empty_batch_renderer() {
    let mut renderer = BatchRenderer::new();
    renderer.build_batches();

    assert_eq!(renderer.batch_count(), 0);
    assert_eq!(renderer.object_count(), 0);
    assert_eq!(renderer.stats().batch_count, 0);
    assert_eq!(renderer.stats().total_objects, 0);
    assert_eq!(renderer.stats().merge_ratio(), 0.0);
}

#[test]
fn test_single_object_batch() {
    let mut renderer = BatchRenderer::new();
    let obj = RenderObject::new(1, identity_transform());
    renderer.add_object(obj);
    renderer.build_batches();

    assert_eq!(renderer.batch_count(), 1);
    assert_eq!(renderer.object_count(), 1);
    assert_eq!(renderer.batches()[0].object_count(), 1);
    assert_eq!(renderer.stats().original_draw_calls, 1);
    assert_eq!(renderer.stats().merged_draw_calls, 1);
    assert_eq!(renderer.stats().merge_ratio(), 0.0);
}

#[test]
fn test_same_material_batching() {
    let mut renderer = BatchRenderer::new();

    // 添加 5 个相同材质的对象
    for _ in 0..5 {
        renderer.add_object(RenderObject::new(1, identity_transform()));
    }

    renderer.build_batches();

    assert_eq!(renderer.batch_count(), 1);
    assert_eq!(renderer.object_count(), 5);
    assert_eq!(renderer.batches()[0].object_count(), 5);
    assert_eq!(renderer.stats().original_draw_calls, 5);
    assert_eq!(renderer.stats().merged_draw_calls, 1);
    assert_eq!(renderer.stats().merge_ratio(), 0.8); // (5-1)/5 = 0.8
}

#[test]
fn test_different_material_batching() {
    let mut renderer = BatchRenderer::new();

    // 添加不同材质的对象
    renderer.add_object(RenderObject::new(1, identity_transform()));
    renderer.add_object(RenderObject::new(2, identity_transform()));
    renderer.add_object(RenderObject::new(3, identity_transform()));

    renderer.build_batches();

    assert_eq!(renderer.batch_count(), 3);
    assert_eq!(renderer.object_count(), 3);
    assert_eq!(renderer.stats().original_draw_calls, 3);
    assert_eq!(renderer.stats().merged_draw_calls, 3);
    assert_eq!(renderer.stats().merge_ratio(), 0.0);
}

#[test]
fn test_mixed_material_batching() {
    let mut renderer = BatchRenderer::new();

    // 添加混合材质的对象（材质 1, 2, 1, 2, 1）
    renderer.add_object(RenderObject::new(1, identity_transform()));
    renderer.add_object(RenderObject::new(2, identity_transform()));
    renderer.add_object(RenderObject::new(1, identity_transform()));
    renderer.add_object(RenderObject::new(2, identity_transform()));
    renderer.add_object(RenderObject::new(1, identity_transform()));

    renderer.build_batches();

    // 排序后应该是：1, 1, 1, 2, 2
    // 应该生成 2 个批次
    assert_eq!(renderer.batch_count(), 2);
    assert_eq!(renderer.object_count(), 5);

    // 验证批次内容
    let batches = renderer.batches();
    assert_eq!(batches[0].material_id, 1);
    assert_eq!(batches[0].object_count(), 3);
    assert_eq!(batches[1].material_id, 2);
    assert_eq!(batches[1].object_count(), 2);

    assert_eq!(renderer.stats().original_draw_calls, 5);
    assert_eq!(renderer.stats().merged_draw_calls, 2);
    assert_eq!(renderer.stats().merge_ratio(), 0.6); // (5-2)/5 = 0.6
}

#[test]
fn test_batch_size_limit() {
    let mut renderer = BatchRenderer::new();

    // 添加 1500 个相同材质的对象（超过 MAX_BATCH_SIZE）
    for _ in 0..1500 {
        renderer.add_object(RenderObject::new(1, identity_transform()));
    }

    renderer.build_batches();

    // 应该分成 2 个批次：1000 + 500
    assert_eq!(renderer.batch_count(), 2);
    assert_eq!(renderer.object_count(), 1500);
    assert_eq!(renderer.batches()[0].object_count(), 1000);
    assert_eq!(renderer.batches()[1].object_count(), 500);
}

#[test]
fn test_batch_size_limit_with_multiple_materials() {
    let mut renderer = BatchRenderer::new();

    // 材质 1: 1200 个对象
    for _ in 0..1200 {
        renderer.add_object(RenderObject::new(1, identity_transform()));
    }

    // 材质 2: 800 个对象
    for _ in 0..800 {
        renderer.add_object(RenderObject::new(2, identity_transform()));
    }

    renderer.build_batches();

    // 材质 1 应该分成 2 个批次（1000 + 200）
    // 材质 2 应该是 1 个批次（800）
    // 总共 3 个批次
    assert_eq!(renderer.batch_count(), 3);
    assert_eq!(renderer.object_count(), 2000);

    let batches = renderer.batches();
    assert_eq!(batches[0].material_id, 1);
    assert_eq!(batches[0].object_count(), 1000);
    assert_eq!(batches[1].material_id, 1);
    assert_eq!(batches[1].object_count(), 200);
    assert_eq!(batches[2].material_id, 2);
    assert_eq!(batches[2].object_count(), 800);
}

#[test]
fn test_clear_renderer() {
    let mut renderer = BatchRenderer::new();

    renderer.add_object(RenderObject::new(1, identity_transform()));
    renderer.add_object(RenderObject::new(2, identity_transform()));
    renderer.build_batches();

    assert_eq!(renderer.batch_count(), 2);
    assert_eq!(renderer.object_count(), 2);

    renderer.clear();

    assert_eq!(renderer.batch_count(), 0);
    assert_eq!(renderer.object_count(), 0);
    assert_eq!(renderer.stats().batch_count, 0);
}

#[test]
fn test_stats_average_batch_size() {
    let mut renderer = BatchRenderer::new();

    // 材质 1: 3 个对象
    for _ in 0..3 {
        renderer.add_object(RenderObject::new(1, identity_transform()));
    }

    // 材质 2: 7 个对象
    for _ in 0..7 {
        renderer.add_object(RenderObject::new(2, identity_transform()));
    }

    renderer.build_batches();

    // 2 个批次，10 个对象，平均 5 个对象/批次
    assert_eq!(renderer.stats().average_batch_size(), 5.0);
}

#[test]
fn test_render_object_with_mesh_id() {
    let obj = RenderObject::new(1, identity_transform()).with_mesh_id(42);

    assert_eq!(obj.material_id, 1);
    assert_eq!(obj.mesh_id, Some(42));
}

#[test]
fn test_batch_is_full() {
    let mut batch = RenderBatch::new(1);

    assert!(!batch.is_full());

    // 添加 MAX_BATCH_SIZE 个对象
    for _ in 0..MAX_BATCH_SIZE {
        batch.add_object(RenderObject::new(1, identity_transform()));
    }

    assert!(batch.is_full());
}
