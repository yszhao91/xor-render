//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_tile_creation() {
    let tile = TerrainTile::new(IVec2::new(0, 0), 0, 64);
    assert_eq!(tile.position(), IVec2::new(0, 0));
    assert_eq!(tile.lod_level(), 0);
    assert_eq!(tile.state(), TileState::Unloaded);
    assert_eq!(tile.heightmap().len(), 64 * 64);
}

#[test]
fn test_tile_state_transitions() {
    let mut tile = TerrainTile::new(IVec2::new(0, 0), 0, 64);

    tile.set_state(TileState::Loading);
    assert_eq!(tile.state(), TileState::Loading);

    tile.set_state(TileState::Loaded);
    assert_eq!(tile.state(), TileState::Loaded);
}

#[test]
fn test_tile_memory_size() {
    let tile = TerrainTile::new(IVec2::new(0, 0), 0, 64);
    let expected_size = 64 * 64 * std::mem::size_of::<f32>();
    assert_eq!(tile.memory_size(), expected_size);
}

#[test]
fn test_streaming_creation() {
    let streaming = TerrainStreaming::new(64);
    assert_eq!(streaming.loaded_tile_count(), 0);
    assert_eq!(streaming.current_memory_usage(), 0);
}

#[test]
fn test_streaming_load_distance() {
    let mut streaming = TerrainStreaming::new(64);
    streaming.set_load_distance(300.0);
    streaming.set_unload_distance(600.0);

    streaming.update(Vec3::ZERO);
    assert!(streaming.loaded_tile_count() > 0);
}

#[test]
fn test_streaming_tile_loading() {
    let mut streaming = TerrainStreaming::new(64);
    streaming.set_load_distance(200.0);

    streaming.update(Vec3::ZERO);

    assert!(streaming.loaded_tile_count() > 0);
    assert!(streaming.get_tile(IVec2::new(0, 0)).is_some());
}

#[test]
fn test_streaming_tile_unloading() {
    let mut streaming = TerrainStreaming::new(64);
    streaming.set_load_distance(200.0);
    streaming.set_unload_distance(300.0);

    streaming.update(Vec3::ZERO);
    let initial_count = streaming.loaded_tile_count();

    streaming.update(Vec3::new(1000.0, 0.0, 1000.0));

    assert!(streaming.loaded_tile_count() != initial_count);
}

#[test]
fn test_streaming_memory_budget() {
    let mut streaming = TerrainStreaming::new(64);
    streaming.set_memory_budget(100 * 1024); // 100KB
    streaming.set_load_distance(500.0);

    streaming.update(Vec3::ZERO);

    assert!(streaming.current_memory_usage() <= streaming.memory_budget);
}

#[test]
fn test_streaming_priority_queue() {
    let mut streaming = TerrainStreaming::new(64);
    streaming.set_load_distance(300.0);

    streaming.update_load_requests(Vec3::new(100.0, 0.0, 100.0));

    assert!(streaming.pending_requests() > 0);
    let priorities = streaming
        .load_queue
        .iter()
        .map(|request| request.priority)
        .collect::<Vec<_>>();
    assert!(
        priorities.windows(2).all(|pair| pair[0] >= pair[1]),
        "加载请求必须按距离优先级从高到低排列"
    );
}

#[test]
fn test_tile_heightmap_access() {
    let mut tile = TerrainTile::new(IVec2::new(0, 0), 0, 64);

    tile.heightmap_mut()[0] = 1.5;
    assert_eq!(tile.heightmap()[0], 1.5);
}
