//! 同帧实际ShadowFamily输入；176B参数不复用相机VP、LOD或M1结果。
use super::super::shadow_pass::Selection;
use super::*;
use crate::canvas_wgpu::uploads::FrameUploads;

#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu::scene) struct ShadowCasterRouteInput {
    pub(in crate::canvas_wgpu::scene) receiver: [u32; 4],
    pub(in crate::canvas_wgpu::scene) selection: Selection,
    pub(in crate::canvas_wgpu::scene) key: super::super::shadow_cascades::ShadowSliceKey,
    pub(in crate::canvas_wgpu::scene) light_view_projection: [[f32; 4]; 4],
    pub(in crate::canvas_wgpu::scene) camera_mask: u32,
    pub(in crate::canvas_wgpu::scene) caster_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct CasterParams {
    pub(super) light_view_projection: [[f32; 4]; 4],
    pub(super) counts: [u32; 4],
    pub(super) levels: [[u32; 4]; 6],
}

impl GpuShadowCasters {
    pub(super) fn route_slot(&self, key: super::super::shadow_cascades::ShadowSliceKey) -> u32 {
        assert!(key.family_slot < self.family_count && key.cascade_index < self.cascade_count);
        key.family_slot * self.cascade_count + key.cascade_index
    }
    pub(in crate::canvas_wgpu::scene) fn write_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        routes: &[ShadowCasterRouteInput],
    ) {
        self.validate_routes(routes);
        for family in routes {
            let slot = self.route_slot(family.key);
            let mut levels = self.scan.levels;
            levels[0][3] = family.camera_mask;
            levels[1][3] = family.caster_mask;
            // 保留原 176 B 布局。全层和局部灯仍将四个字清零。
            let windows = match family.selection {
                Selection::Cached => continue,
                Selection::Full => [0; 4],
                Selection::Windows(w) => w,
            };
            for (level, word) in levels[2..].iter_mut().zip(windows) {
                level[3] = word;
            }
            // 分层扫描只读 xy，w 存掩码和重画窗口，z 存灯光投影方向与范围。
            for (level, word) in levels.iter_mut().zip(family.receiver) {
                level[2] = word;
            }
            let params = CasterParams {
                light_view_projection: family.light_view_projection,
                counts: [self.candidates, self.bins, slot, slot * self.candidates],
                levels,
            };
            uploads.retain_resource(self.leases[PARAMS].clone());
            uploads.write(
                encoder,
                &self.buffers[PARAMS],
                u64::from(slot) * self.stride,
                bytemuck::bytes_of(&params),
            );
        }
    }

    pub(super) fn validate_routes(&self, routes: &[ShadowCasterRouteInput]) {
        assert_eq!(
            routes.len(),
            self.route_count as usize,
            "必须来自同次获准实际family目录"
        );
        for (slot, input) in routes.iter().enumerate() {
            assert_eq!(
                self.route_slot(input.key) as usize,
                slot,
                "family/cascade输出必须连续且同顺序"
            );
            assert!(
                input
                    .light_view_projection
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite()),
                "实际lightVP必须有限"
            );
        }
    }
}
