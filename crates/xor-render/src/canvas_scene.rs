//! Canvas三维场景的公共数据/交互合同；只装配与导出，不依赖宿主UI。
mod animation;
mod change_log;
mod delta;
mod environment;
mod gizmo_basis;
mod helpers;
pub use gizmo_basis::CanvasGizmoBasis;
pub use helpers::{CanvasGridHelper, CanvasHelperError, canvas_axes_helper, canvas_bounds_helper};
mod hlod;
mod interaction;
mod interaction_role;
pub use interaction_role::CanvasInteractionRole;
mod navigation;
mod pixel_context;
pub use navigation::{CanvasNavigationFrame, CanvasNavigationGesture};
pub use pixel_context::{CanvasPixelContextError, CanvasPixelQueryContext};
mod layers;
pub(crate) mod light_validation;
mod lightmap;
mod local_shadow;
mod objects;
mod particle;
mod reflection_probe;
mod shadow_policy;
mod snapshot;
mod surface_sample;
pub use surface_sample::CanvasSurfaceSample;
mod solar;
mod terrain;
pub(crate) mod transform;
pub use transform::instance_transform;
mod view;
mod wind;
pub use animation::CanvasAnimationPoseUpdate;
pub use change_log::{CanvasSceneChangeLog, CanvasSceneCursor, CanvasSceneLogChanges};
pub use delta::{CanvasDeltaError, CanvasInstanceDelta, CanvasInstanceUpdate};
pub use environment::{
    CanvasAtmosphere, CanvasDiffuseTransfer, CanvasEnvironmentError, CanvasFogError,
    CanvasForecastConfig, CanvasForecastPreset, CanvasForecastWindow, CanvasHeightFog,
    CanvasMoonTextures, CanvasSceneEnvironment, CanvasSceneEnvironmentUpdate, CanvasShelterShape,
    CanvasShelterVolume, CanvasWeather, CanvasWeatherExposure, CanvasWeatherForecast,
    CanvasWeatherPortal, CanvasWeatherReport, CanvasWeatherShelter, CanvasWeatherState,
    CanvasWeatherSun, EnvironmentMode,
};
#[cfg(test)]
pub(crate) use hlod::hlod_author_forest_requires_atomic_membership_and_preserves_legacy_scene;
pub use hlod::{CanvasHlodError, CanvasHlodGroup, CanvasHlodSourceProof, validate_hlod_groups};
mod editor_guides;
pub use editor_guides::*;
pub use interaction::{
    CanvasCameraCommand, CanvasGizmoAxis, CanvasGizmoCoupling, CanvasGizmoInteraction,
    CanvasGizmoMode, CanvasGizmoPhase, CanvasGizmoSpace, CanvasInputOutcome, CanvasInteractionMode,
    CanvasObjectDragInteraction, CanvasObjectDragPhase, CanvasSelectionRay, CanvasStandardView,
};
pub use layers::CanvasLayerMask;
pub use lightmap::{
    CanvasLightmapBinding, CanvasLightmapError, CanvasLightmapState, LightmapBakeSourceCapture,
    capture_lightmap_bake_source, qualify_lightmap_receiver,
};
pub use local_shadow::CanvasLocalShadowSettings;
pub use objects::{CanvasDisplayStyle, CanvasMaterialBinding, CanvasSceneObject, CanvasSceneShape};
pub use particle::{
    CanvasParticleEmitter, CanvasParticleError, CanvasParticleParameters,
    MAX_CANVAS_PARTICLE_EMITTERS, MAX_CANVAS_PARTICLES, validate_particle_emitters,
};
pub use reflection_probe::{
    CanvasReflectionProbeError, CanvasReflectionProbeVolume, CanvasSceneReflectionProbe,
    MAX_CANVAS_REFLECTION_PROBES, validate_reflection_probe_directory,
};
pub use shadow_policy::CanvasShadowCasterPolicy;
pub use snapshot::{CanvasSceneChanges, CanvasSceneSnapshot};
pub use solar::{
    CanvasLunarPosition, CanvasSolarParameters, CanvasSolarPosition, evaluate_lunar_direction,
    evaluate_solar_direction,
};
pub use terrain::{CanvasTerrainBinding, validate_terrain_directory};
pub use view::{CanvasLightKind, CanvasProjection, CanvasSceneCamera, CanvasSceneLight};
pub use wind::{CanvasWindError, CanvasWindParameters};
#[cfg(test)]
mod scene_change_tests;
