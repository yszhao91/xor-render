//! 静态阴影签名构造；只记录会改变当前真实shadow raster输出的输入。
use super::super::{shadow_families::ShadowFamilyRef, SceneRenderer};
use super::{ShadowCacheFrame, ShadowCacheSignature, ShadowLayerSignature};
use crate::canvas_wgpu::views::FrameViewsPlan;

impl SceneRenderer {
    /// 构建源修订、相机、层级选择和真实光照层矩阵的精确签名。
    pub(in crate::canvas_wgpu::scene) fn shadow_cache_signature(
        &self,
        family: ShadowFamilyRef<'_>,
        slot: u32,
        projection: Option<[[f32; 4]; 4]>,
        views: &FrameViewsPlan,
        frame: ShadowCacheFrame,
        routes: &[super::super::shadow_casters::ShadowCasterRouteInput],
    ) -> Option<ShadowCacheSignature> {
        let view = views
            .views()
            .iter()
            .find(|view| view.output_slot == family.representative_view)?;
        let request = views.requests().get(family.representative_view as usize)?;
        let layout = self.shadow_families.layout_key();
        let layout = layout.get(slot as usize)?;
        let wind = self
            .wind
            .pending
            .as_ref()
            .map(|candidate| super::layers::WindPose {
                entries: candidate.snapshot.entries.clone(),
                direction: candidate
                    .snapshot
                    .weather_direction
                    .map(|v| v.map(f32::to_bits)),
            });
        let grouped = self.shadow_casters_active
            && self.shadow_casters.is_some()
            && self.indirect_index_mode.global_first_instance();
        let layers = family
            .layers()
            .map(|layer| {
                let route = self
                    .shadow_geometry
                    .caster_routes()
                    .find(|route| route.key == layer.key());
                let matrix = if self.config.uses_shadow_cascades() {
                    route.map(|route| route.light_view_projection)
                } else {
                    projection
                };
                // 与 draw_shadow_slice 使用同一组物理箱及保守裁剪。图层无风动物时不受其它层的风相位影响。
                let wind = wind
                    .as_ref()
                    .filter(|_| {
                        super::super::shadow_draw_routes::ShadowDrawRoutes::for_light(
                            &self.mesh, grouped, matrix,
                        )
                        .any(|route| self.mesh.batches[route.base_batch].wind_recipe.is_some())
                    })
                    .cloned();
                let footprint = if super::super::split_light::kernel::selected().dirty
                    && grouped
                    && views.views().len() == 1
                    && self.config.uses_shadow_cascades()
                {
                    self.shadow_geometry
                        .families()
                        .iter()
                        .find(|g| g.family_slot == slot)
                        .and_then(|g| {
                            let i = layer.key().cascade_index as usize;
                            if Some(g.params.light_view_projections[i]) != matrix {
                                return None;
                            }
                            super::super::shadow_pass::receiver_footprint(
                                *view,
                                &g.params,
                                i,
                                family.resolution,
                            )
                        })
                } else {
                    None
                };
                ShadowLayerSignature {
                    footprint,
                    receiver: routes
                        .iter()
                        .find(|r| r.key == layer.key())
                        .map_or([0; 4], |r| r.receiver),
                    wind,
                    matrix: matrix.map(matrix_bits),
                    caster_mask: route
                        .map_or(self.lighting.directional_shadow_caster_mask, |route| {
                            route.caster_mask
                        }),
                    camera_mask: route.map_or(view.cull_mask, |route| route.camera_mask),
                }
            })
            .collect();
        let camera = super::super::view_params::columns(view.camera.view_projection());
        Some(ShadowCacheSignature {
            scene_revision: frame.scene_revision,
            asset_revision: frame.asset_revision,
            texture_revision: frame.texture_revision,
            texture_residency_revision: frame.texture_residency_revision,
            world_origin: frame.world_origin,
            family_key: layout.key.clone(),
            family_slot: slot,
            target_allocation: family.lease.id(),
            resolution: family.resolution,
            cascade_count: family.cascade_count,
            shadow_depth_bias: self.config.shadow_depth_bias,
            view_id: request.id.clone(),
            view_slot: family.representative_view,
            view_rect: [view.rect.x, view.rect.y, view.rect.width, view.rect.height],
            camera_cut_revision: view.cut_revision,
            camera_mask: view.cull_mask,
            camera_view_projection: matrix_bits(camera),
            lod_active: self.lod_active_views[family.representative_view as usize],
            hlod_cut: self.hlod.cut_digests[family.representative_view as usize],
            layers,
        })
    }
}

fn matrix_bits(matrix: [[f32; 4]; 4]) -> [u32; 16] {
    std::array::from_fn(|index| matrix[index / 4][index % 4].to_bits())
}
