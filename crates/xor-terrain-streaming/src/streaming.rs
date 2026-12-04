//! 原所有者的streaming职责；复用同一模型和执行合同。
use super::*;

/// 加载请求
#[derive(Debug, Clone)]
pub(super) struct LoadRequest {
    pub(super) position: IVec2,
    pub(super) lod_level: u32,
    pub(super) priority: f32,
}

/// 地形流式加载管理器
pub struct TerrainStreaming {
    pub(super) tiles: HashMap<IVec2, TerrainTile>,
    pub(super) load_queue: VecDeque<LoadRequest>,
    pub(super) tile_size: usize,
    pub(super) load_distance: f32,
    pub(super) unload_distance: f32,
    pub(super) memory_budget: usize,
    pub(super) current_memory: usize,
}

impl TerrainStreaming {
    pub fn new(tile_size: usize) -> Self {
        Self {
            tiles: HashMap::new(),
            load_queue: VecDeque::new(),
            tile_size,
            load_distance: 500.0,
            unload_distance: 1000.0,
            memory_budget: 512 * 1024 * 1024, // 512MB
            current_memory: 0,
        }
    }

    pub fn set_load_distance(&mut self, distance: f32) {
        self.load_distance = distance;
    }

    pub fn set_unload_distance(&mut self, distance: f32) {
        self.unload_distance = distance;
    }

    pub fn set_memory_budget(&mut self, budget: usize) {
        self.memory_budget = budget;
    }

    pub fn update(&mut self, viewer_position: Vec3) {
        self.update_load_requests(viewer_position);
        self.process_load_queue();
        self.unload_distant_tiles(viewer_position);
    }

    pub(super) fn update_load_requests(&mut self, viewer_position: Vec3) {
        let viewer_tile = IVec2::new(
            (viewer_position.x / self.tile_size as f32) as i32,
            (viewer_position.z / self.tile_size as f32) as i32,
        );

        let radius = (self.load_distance / self.tile_size as f32).ceil() as i32;

        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let tile_pos = viewer_tile + IVec2::new(dx, dy);
                let tile_center = Vec3::new(
                    tile_pos.x as f32 * self.tile_size as f32,
                    0.0,
                    tile_pos.y as f32 * self.tile_size as f32,
                );

                let distance = viewer_position.distance(tile_center);

                if distance <= self.load_distance && !self.tiles.contains_key(&tile_pos) {
                    let priority = 1.0 / (distance + 1.0);
                    self.load_queue.push_back(LoadRequest {
                        position: tile_pos,
                        lod_level: 0,
                        priority,
                    });
                }
            }
        }

        self.load_queue
            .make_contiguous()
            .sort_by(|a, b| b.priority.partial_cmp(&a.priority).unwrap());
    }

    pub(super) fn process_load_queue(&mut self) {
        while let Some(request) = self.load_queue.pop_front() {
            if self.tiles.contains_key(&request.position) {
                continue;
            }

            let tile = TerrainTile::new(request.position, request.lod_level, self.tile_size);
            let memory_size = tile.memory_size();

            if self.current_memory + memory_size > self.memory_budget {
                self.load_queue.push_front(request);
                break;
            }

            self.current_memory += memory_size;
            self.tiles.insert(request.position, tile);
        }
    }

    pub(super) fn unload_distant_tiles(&mut self, viewer_position: Vec3) {
        let mut to_unload = Vec::new();

        for (pos, tile) in &self.tiles {
            let tile_center = Vec3::new(
                pos.x as f32 * self.tile_size as f32,
                0.0,
                pos.y as f32 * self.tile_size as f32,
            );

            let distance = viewer_position.distance(tile_center);

            if distance > self.unload_distance {
                to_unload.push(*pos);
                self.current_memory = self.current_memory.saturating_sub(tile.memory_size());
            }
        }

        for pos in to_unload {
            self.tiles.remove(&pos);
        }
    }

    pub fn get_tile(&self, position: IVec2) -> Option<&TerrainTile> {
        self.tiles.get(&position)
    }

    pub fn get_tile_mut(&mut self, position: IVec2) -> Option<&mut TerrainTile> {
        self.tiles.get_mut(&position)
    }

    pub fn loaded_tile_count(&self) -> usize {
        self.tiles.len()
    }

    pub fn current_memory_usage(&self) -> usize {
        self.current_memory
    }

    pub fn pending_requests(&self) -> usize {
        self.load_queue.len()
    }
}
