//! 只观察各真实Surface域的单程序Owner，不增PSO或复制程序目录。
use super::*;
use crate::canvas_wgpu::scene::material_programs::AuthorProgramOwner;

pub(in crate::canvas_wgpu::scene) struct TestSurfaceOwner {
    pub scope: u8,
    pub output_key: usize,
    pub program: [u8; 32],
    pub resource_family: u8,
    pub controlled: bool,
    pub raster: u8,
    pub visible: bool,
    pub owner: Arc<AuthorProgramOwner>,
}
impl SurfaceOutputState {
    pub(in crate::canvas_wgpu::scene) fn test_author_owners(&self) -> Vec<TestSurfaceOwner> {
        let mut result = Vec::new();
        for (scope, values) in [
            (0, self.author_producers.as_slice()),
            (1, self.author_dynamic_producers.as_slice()),
            (2, self.wind_author_producers.as_slice()),
        ] {
            for (output_key, producer) in values.iter().enumerate() {
                if let Some(producer) = producer {
                    for ((program, resource_family, controlled, raster), variant) in
                        &producer.specialized
                    {
                        result.push(TestSurfaceOwner {
                            scope,
                            output_key,
                            program: *program,
                            resource_family: *resource_family,
                            controlled: *controlled,
                            raster: *raster,
                            visible: variant.visible.is_some(),
                            owner: variant.owner.clone(),
                        });
                    }
                }
            }
        }
        result
    }
    pub(in crate::canvas_wgpu::scene) fn test_author_passthrough(&self) -> Vec<[u8; 32]> {
        self.author_producers
            .iter()
            .chain(&self.author_dynamic_producers)
            .chain(&self.wind_author_producers)
            .flatten()
            .flat_map(|p| p.passthrough.iter().copied())
            .collect()
    }
}
