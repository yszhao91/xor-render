//! 单一灯源目录与固定GPU ABI；光源索引沿原Uniform/Storage灯顺序。
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) const MAX_FAMILIES: usize = 8;
pub(in crate::canvas_wgpu::scene) const MAX_FACES: usize = 48;
pub(in crate::canvas_wgpu::scene) const LOOKUP_BYTES: u64 = 3344;
pub(in crate::canvas_wgpu::scene) const RASTER_BYTES: u64 = 80;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::canvas_wgpu::scene) struct LocalShadowFamily {
    pub light_index: u32,
    pub camera_mask: u32,
    pub caster_mask: u32,
    pub position: [f32; 3],
    pub first_face: u32,
    pub face_count: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu::scene) struct LocalShadowLookup {
    pub matrices: [[[f32; 4]; 4]; MAX_FACES],
    pub positions: [[f32; 4]; MAX_FAMILIES],
    pub mappings: [[u32; 4]; MAX_FAMILIES],
    pub counts: [u32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu::scene) struct LocalShadowRasterParams {
    pub matrix: [[f32; 4]; 4],
    pub masks: [u32; 4],
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::canvas_wgpu::scene) struct LocalShadowGeometry {
    pub families: Vec<LocalShadowFamily>,
    pub faces: Vec<LocalShadowRasterParams>,
    pub resolution: u32,
    pub view_families: [Vec<u32>; 16],
    pub view_masks: [Option<u32>; 16],
    pub diagnostics: crate::production::LocalShadowDiagnostics,
}
impl LocalShadowGeometry {
    pub fn enabled(&self) -> bool {
        !self.faces.is_empty()
    }
    /// 未选灯不存在lookup；固定剩余lane清零，不借上一帧矩阵。
    pub fn lookup(&self, slot: u32) -> LocalShadowLookup {
        use bytemuck::Zeroable;
        let mut out = LocalShadowLookup::zeroed();
        for (dst, face) in out.matrices.iter_mut().zip(&self.faces) {
            *dst = face.matrix;
        }
        for (dst, &family) in self.view_families[slot as usize].iter().enumerate() {
            let f = &self.families[family as usize];
            out.positions[dst] = [f.position[0], f.position[1], f.position[2], 0.0];
            out.mappings[dst] = [f.light_index, f.first_face, f.face_count, 0];
        }
        out.counts = [
            self.view_families[slot as usize].len() as u32,
            self.faces.len() as u32,
            self.resolution,
            0,
        ];
        out
    }
    pub fn caster_routes(&self) -> Vec<super::super::shadow_casters::ShadowCasterRouteInput> {
        self.faces
            .iter()
            .enumerate()
            .map(
                |(i, f)| super::super::shadow_casters::ShadowCasterRouteInput {
                    selection: Default::default(),
                    receiver: [0; 4],
                    key: super::super::shadow_cascades::ShadowSliceKey {
                        family_slot: i as u32,
                        cascade_index: 0,
                    },
                    light_view_projection: f.matrix,
                    camera_mask: f.masks[0],
                    caster_mask: f.masks[1],
                },
            )
            .collect()
    }
}
pub(in crate::canvas_wgpu::scene) type LocalShadowGeometryRef = Arc<LocalShadowGeometry>;
