//! 源快照原子转换：任何尾项失败都不会发布部分局部场景。
use super::{CanvasWorldError, CanvasWorldFrame, CanvasWorldSceneSnapshot};
use crate::canvas::RenderCanvasRequest;
use crate::canvas::{CanvasVisibilityDistance, RenderViewCamera};
use crate::canvas_scene::{CanvasSceneCamera, CanvasSceneSnapshot};

impl CanvasWorldFrame {
    /// 整批世界视图先通过纯数学准入；尾相机错误不产生任何 GPU/场景副作用。
    /// None 继承当前局部 Orbit；显式相机始终是 f64 世界源。
    pub fn localize_requests(
        self,
        requests: &[RenderCanvasRequest<f64>],
    ) -> Result<Vec<RenderCanvasRequest>, CanvasWorldError> {
        requests
            .iter()
            .map(|request| {
                let view_camera = request
                    .view_camera
                    .map(|view| {
                        self.view_camera(view.camera, view.cut_revision, view.visibility_distance)
                    })
                    .transpose()?;
                Ok(RenderCanvasRequest {
                    id: request.id.clone(),
                    rect: request.rect,
                    profile: request.profile,
                    clear_color: request.clear_color,
                    view_camera,
                    auxiliary_outputs: request.auxiliary_outputs,
                })
            })
            .collect()
    }
    /// 同一原点转换所有对象、世界拾取轨迹、灯和作者相机；源数据保持不变。
    pub fn localize(
        self,
        source: &CanvasWorldSceneSnapshot,
    ) -> Result<CanvasSceneSnapshot, CanvasWorldError> {
        crate::canvas_scene::validate_reflection_probe_directory(&source.reflection_probes)
            .map_err(|e| CanvasWorldError::InvalidReflectionProbe(e.to_string()))?;
        crate::canvas_scene::validate_particle_emitters(&source.particle_emitters)
            .map_err(|e| CanvasWorldError::InvalidParticle(e.to_string()))?;
        let objects = source
            .objects
            .iter()
            .map(|object| {
                let position = self.local_position(object.position)?;
                let path = object
                    .pick_path
                    .iter()
                    .map(|point| self.local_position(*point))
                    .collect::<Result<_, _>>()?;
                Ok(object.clone().with_coordinates(position, path))
            })
            .collect::<Result<_, CanvasWorldError>>()?;
        let lights = source
            .lights
            .iter()
            .map(|light| {
                Ok(light
                    .clone()
                    .with_position(self.local_position(light.position)?))
            })
            .collect::<Result<_, CanvasWorldError>>()?;
        let camera = source
            .camera
            .map(|camera| self.local_camera(camera))
            .transpose()?;
        let mut environment = source.environment.clone();
        if let Some(atmosphere) = &mut environment.atmosphere {
            let [x, _, z] = self.origin();
            atmosphere.cloud_base_height_m =
                f64::from(self.local_position([x, atmosphere.cloud_base_height_m, z])?[1]);
            atmosphere.cloud_origin_xz_m =
                [x, z].map(crate::canvas_scene::CanvasAtmosphere::centered_phase_m);
        }
        if let Some(fog) = &environment.fog {
            let mut local = fog
                .localized(self.origin()[1])
                .map_err(|e| CanvasWorldError::InvalidEnvironment(e.to_string()))?;
            // 基高和几何采用同一世界框架量化门；不能在GPU减大坐标。
            local.base_height_m = f64::from(
                self.local_position([self.origin()[0], fog.base_height_m, self.origin()[2]])?[1],
            );
            environment.fog = Some(local);
        }
        Ok(CanvasSceneSnapshot {
            objects,
            terrain_bindings: source.terrain_bindings.clone(),
            particle_emitters: source
                .particle_emitters
                .iter()
                .map(|emitter| {
                    Ok(emitter
                        .clone()
                        .with_position(self.local_position(emitter.position)?))
                })
                .collect::<Result<_, CanvasWorldError>>()?,
            lights,
            camera,
            environment,
            hlod_groups: source.hlod_groups.clone(),
            reflection_probes: source
                .reflection_probes
                .iter()
                .map(|probe| {
                    Ok(probe
                        .clone()
                        .with_position(self.local_position(probe.position)?))
                })
                .collect::<Result<_, CanvasWorldError>>()?,
        })
    }

    /// 显式独立视图必须使用本场景同一个框架；不改变相机可见层与投影约定。
    pub fn local_camera(
        self,
        source: CanvasSceneCamera<f64>,
    ) -> Result<CanvasSceneCamera, CanvasWorldError> {
        let position = self.local_position(source.position)?;
        let target = source
            .target
            .map(|point| self.local_position(point))
            .transpose()?;
        let local = source.with_coordinates(position, target);
        crate::canvas::author_camera::validate_author_camera(local)
            .map_err(CanvasWorldError::InvalidCamera)?;
        Ok(local)
    }

    /// 生成真实逐视图请求所需相机，保持 cut 与距离策略由宿主管理。
    pub fn view_camera(
        self,
        source: CanvasSceneCamera<f64>,
        cut_revision: u64,
        visibility_distance: CanvasVisibilityDistance,
    ) -> Result<RenderViewCamera, CanvasWorldError> {
        Ok(RenderViewCamera {
            camera: self.local_camera(source)?,
            cut_revision,
            visibility_distance,
        })
    }
}
