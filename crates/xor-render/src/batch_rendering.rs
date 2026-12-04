use std::collections::HashMap;

/// Batch key for grouping draw calls
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BatchKey {
    pub material_id: u64,
    pub mesh_id: u64,
}

/// Batch instance data
#[derive(Debug, Clone)]
pub struct BatchInstance {
    pub transform: [[f32; 4]; 4], // 4x4 matrix
}

/// Render batch
#[derive(Debug)]
pub struct RenderBatch {
    pub key: BatchKey,
    pub instances: Vec<BatchInstance>,
}

impl RenderBatch {
    pub fn new(key: BatchKey) -> Self {
        Self {
            key,
            instances: Vec::new(),
        }
    }

    pub fn add_instance(&mut self, instance: BatchInstance) {
        self.instances.push(instance);
    }

    pub fn instance_count(&self) -> usize {
        self.instances.len()
    }
}

/// Batch renderer
#[derive(Debug, Default)]
pub struct BatchRenderer {
    batches: HashMap<BatchKey, RenderBatch>,
}

impl BatchRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add instance to batch
    pub fn add_instance(&mut self, key: BatchKey, instance: BatchInstance) {
        self.batches
            .entry(key.clone())
            .or_insert_with(|| RenderBatch::new(key))
            .add_instance(instance);
    }

    /// Get all batches
    pub fn batches(&self) -> impl Iterator<Item = &RenderBatch> {
        self.batches.values()
    }

    /// Clear all batches
    pub fn clear(&mut self) {
        self.batches.clear();
    }

    /// Get batch count
    pub fn batch_count(&self) -> usize {
        self.batches.len()
    }

    /// Get total instance count
    pub fn total_instance_count(&self) -> usize {
        self.batches.values().map(|b| b.instance_count()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_batch_renderer() {
        let mut renderer = BatchRenderer::new();

        let key = BatchKey {
            material_id: 1,
            mesh_id: 1,
        };

        let instance = BatchInstance {
            transform: [[1.0, 0.0, 0.0, 0.0]; 4],
        };

        renderer.add_instance(key.clone(), instance.clone());
        renderer.add_instance(key, instance);

        assert_eq!(renderer.batch_count(), 1);
        assert_eq!(renderer.total_instance_count(), 2);
    }

    #[test]
    fn test_multiple_batches() {
        let mut renderer = BatchRenderer::new();

        let key1 = BatchKey {
            material_id: 1,
            mesh_id: 1,
        };
        let key2 = BatchKey {
            material_id: 2,
            mesh_id: 1,
        };

        let instance = BatchInstance {
            transform: [[1.0, 0.0, 0.0, 0.0]; 4],
        };

        renderer.add_instance(key1, instance.clone());
        renderer.add_instance(key2, instance);

        assert_eq!(renderer.batch_count(), 2);
    }
}
