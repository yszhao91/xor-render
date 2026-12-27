//! 一次纯数学准入；同一矩阵只写一次计划，caster/raster/FS全部借它。
use super::{fit, split, types::PreparedShadowFamily, ShadowCsmParams, ShadowSliceKey};
use crate::canvas_wgpu::{
    scene::{
        bounds::SceneAabb, lighting::SceneLighting, shadow_casters::ShadowCasterRouteInput,
        shadow_families::ShadowFamiliesPlan,
    },
    views::FrameViewsPlan,
    CanvasRenderError,
};
use crate::production::ShadowCascadeSettings;

#[derive(Default, Debug)]
pub(in crate::canvas_wgpu) struct FrameShadowGeometryPlan {
    families: Vec<PreparedShadowFamily>,
}

impl FrameShadowGeometryPlan {
    /// GPU 矩阵仍属于旧提交。只有下一次拟合要读取的 CPU 格点转换到新局部系。
    pub(in crate::canvas_wgpu::scene) fn reset_anchors(&mut self, delta: Option<[f64; 3]>) {
        for family in &mut self.families {
            for anchor in &mut family.anchors {
                *anchor = delta.and_then(|d| {
                    let mut shifted = (*anchor)?;
                    shifted.origin = std::array::from_fn(|i| shifted.origin[i] + d[i]);
                    shifted
                        .origin
                        .into_iter()
                        .all(f64::is_finite)
                        .then_some(shifted)
                });
            }
        }
    }
    /// 所有可能失败的相机/灯/矩阵计算先于Scope与任何Copy；无CSM则不改Single数学。
    pub(in crate::canvas_wgpu::scene) fn prepare(
        &self,
        views: &FrameViewsPlan,
        families: &ShadowFamiliesPlan,
        lighting: SceneLighting,
        root: Option<SceneAabb>,
        settings: ShadowCascadeSettings,
    ) -> Result<Self, CanvasRenderError> {
        settings
            .validate()
            .map_err(|e| CanvasRenderError::InvalidShadowCascades {
                field: e.field,
                reason: e.reason,
            })?;
        if families.cascade_count() == 1 || families.route_count() == 0 {
            return Ok(Self::default());
        }
        let layouts = families.layout_key();
        let mut result = Self {
            families: Vec::with_capacity(layouts.len()),
        };
        for route in families.family_routes() {
            let view = views
                .views()
                .iter()
                .find(|view| view.output_slot == route.representative_view)
                .ok_or(CanvasRenderError::InvalidCanvasView {
                    view_id: String::new(),
                    reason: "阴影族代表view必须存在于同次获准目录",
                })?;
            let id = &views.requests()[route.representative_view as usize].id;
            let key = &layouts[route.family_slot as usize].key;
            let prepared = (|| {
                let splits = split::prepare(view.camera, route.cascade_count, settings)?;
                let direction = lighting.resolved_view_direction(view.camera);
                let resolution = route.resolution;
                let (_, forward, _) = view.camera.light_depth_camera();
                let identity =
                    crate::canvas_wgpu::scene::view_params::columns(rcmg_core::Mat4::IDENTITY);
                let mut params = ShadowCsmParams {
                    light_view_projections: [identity; 4],
                    split_far: splits.far,
                    blend_start: splits.blend_start,
                    bias_texel: [[0.0; 4]; 4],
                    camera_forward: [forward[0], forward[1], forward[2], 0.0],
                    fade: [splits.distance, splits.fade_start, splits.near, 0.0],
                    counts: [route.cascade_count, resolution, 0, 0],
                };
                let last = self
                    .families
                    .iter()
                    .find(|family| family.key == *key && family.cut_revision == view.cut_revision);
                let mut anchors = [None; 4];
                for (cascade, anchor) in anchors
                    .iter_mut()
                    .enumerate()
                    .take(route.cascade_count as usize)
                {
                    let slice = view
                        .camera
                        .frustum_slice(splits.fit_near[cascade], splits.far[cascade])?;
                    let fit = fit::prepare(
                        slice,
                        direction,
                        root,
                        resolution,
                        settings,
                        last.and_then(|family| family.anchors[cascade]),
                    )?;
                    *anchor = Some(fit.anchor);
                    params.light_view_projections[cascade] = fit.matrix;
                    params.bias_texel[cascade] = fit.bias_texel;
                }
                Ok(PreparedShadowFamily {
                    key: key.clone(),
                    cut_revision: view.cut_revision,
                    anchors,
                    family_slot: route.family_slot,
                    params,
                    camera_mask: view.cull_mask,
                    caster_mask: lighting.directional_shadow_caster_mask,
                })
            })()
            .map_err(|e| match e {
                CanvasRenderError::InvalidCanvasView { reason, .. } => {
                    CanvasRenderError::InvalidCanvasView {
                        view_id: id.clone(),
                        reason,
                    }
                }
                other => other,
            })?;
            result.families.push(prepared);
        }
        Ok(result)
    }
    pub(in crate::canvas_wgpu::scene) fn families(&self) -> &[PreparedShadowFamily] {
        &self.families
    }
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.families.len() as u64 * 400
    }
    pub(in crate::canvas_wgpu::scene) fn caster_routes(
        &self,
    ) -> impl Iterator<Item = ShadowCasterRouteInput> + Clone + '_ {
        self.families.iter().flat_map(|family| {
            (0..family.params.counts[0]).map(move |cascade_index| ShadowCasterRouteInput {
                selection: Default::default(),
                receiver: [0; 4],
                key: ShadowSliceKey {
                    family_slot: family.family_slot,
                    cascade_index,
                },
                light_view_projection: family.params.light_view_projections[cascade_index as usize],
                camera_mask: family.camera_mask,
                caster_mask: family.caster_mask,
            })
        })
    }
}
