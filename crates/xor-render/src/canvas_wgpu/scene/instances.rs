//! 持久化实例槽位与快照兼容层；结构变化交回场景装配，局部变化生成脏记录。

#[cfg(test)]
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use super::mesh::SceneInstance;
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasMaterialBinding, CanvasSceneObject, CanvasSceneShape,
    CanvasSceneSnapshot,
};

mod types;
use types::{mirrored_scale, InstanceRecord, InstanceState};
pub(super) use types::{InstanceChanges, PersistentInstances};

mod capture;
mod changes;
mod lod_eligibility;
mod planning;
mod planning_mesh;
mod projected;
use planning_mesh::PlanningMesh;
mod preparation;
mod shadow_policy;
#[cfg(test)]
mod shadow_policy_tests;
mod validation;
pub(super) use validation::{dirty_ranges, validate_instance, validate_scene};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod frame_contracts;
#[cfg(test)]
mod gizmo_basis_tests;

#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod material_source_tests;
#[cfg(test)]
mod preparation_tests;

#[cfg(test)]
mod phase_bench;
#[cfg(test)]
mod phase_reference;
