//! 只运行原pure builder；源载荷仍借同Arc，最终GPU/PSO资格由原事务复验。
use super::super::{
    materials::lightmap::LightmapReceiverPlan,
    mesh::{SceneMesh, SceneMeshAssetView, build_scene_with_lightmaps},
};
use super::{SceneCpuProfile, budget, cancel};
use crate::{
    canvas_scene::{CanvasSceneSnapshot, capture_lightmap_bake_source},
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceLease},
    canvas_world::CanvasWorldSceneSnapshot,
    production::{RenderAssetSnapshot, SceneCpuWorkerReceipt},
};
use std::sync::atomic::AtomicBool;
use web_time::Instant;

/// 仅一次消费的不透明CPU候选；不是Ready资产银行/世界或GPU状态。
pub struct PreparedSceneCpu {
    pub(in crate::canvas_wgpu::scene) profile: SceneCpuProfile,
    pub(in crate::canvas_wgpu::scene) scene: CanvasSceneSnapshot,
    pub(in crate::canvas_wgpu::scene) assets: RenderAssetSnapshot,
    pub(in crate::canvas_wgpu::scene) sources: super::sources::CpuAssetSources,
    pub(in crate::canvas_wgpu::scene) instances: super::super::instances::PersistentInstances,
    pub(in crate::canvas_wgpu::scene) lightmap: Option<xor_asset::LightmapBakeSourceProof>,
    pub(in crate::canvas_wgpu::scene) mesh: SceneMesh,
    pub(in crate::canvas_wgpu::scene) geometry_lease: ResourceLease,
    pub(in crate::canvas_wgpu::scene) _input_lease: ResourceLease,
    pub(in crate::canvas_wgpu::scene) receipt: SceneCpuWorkerReceipt,
}
impl PreparedSceneCpu {
    /// 真实worker成本及CPU容量凭证ID；只在该profile额度scope中解释。
    pub fn receipt(&self) -> SceneCpuWorkerReceipt {
        self.receipt
    }
    pub(in crate::canvas_wgpu) fn lightmap_proof(
        &self,
    ) -> Option<xor_asset::LightmapBakeSourceProof> {
        self.lightmap
    }
    /// 原opaque资格，宿主用于同slot/world/gizmo变更取消，不重新建立primitive。
    pub fn profile(&self) -> &SceneCpuProfile {
        &self.profile
    }
}
impl std::fmt::Debug for PreparedSceneCpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreparedSceneCpu")
            .field("receipt", &self.receipt)
            .finish_non_exhaustive()
    }
}
impl SceneCpuProfile {
    /// 调用线程执行CPU工作；宿主把本调用放到已有单slot任务，不在GUI上调用。
    pub fn prepare(
        &self,
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        cancel: &AtomicBool,
    ) -> Result<PreparedSceneCpu, CanvasRenderError> {
        let started = Instant::now();
        cancel::checkpoint(Some(cancel))?;
        if self.world.origin() != [0.; 3] && scene.objects.iter().any(|o| o.lightmap.is_some()) {
            return Err(CanvasRenderError::SceneCpuPreparationInvalid {
                reason: "非零世界原点静态GI必须使用prepare_world的真实f64源",
            });
        }
        let proof = || {
            scene
                .objects
                .iter()
                .any(|o| o.lightmap.is_some())
                .then(|| {
                    capture_lightmap_bake_source(scene, assets)
                        .ok()
                        .map(|p| p.proof)
                })
                .flatten()
        };
        self.prepare_with_proof::<false>(scene, assets, proof, cancel, started)
    }
    /// 世界源先经原localize；静态GI证明仍采原f64作者，不由局部f32重建。
    pub fn prepare_world(
        &self,
        source: &CanvasWorldSceneSnapshot,
        assets: &RenderAssetSnapshot,
        cancel: &AtomicBool,
    ) -> Result<PreparedSceneCpu, CanvasRenderError> {
        let started = Instant::now();
        cancel::checkpoint(Some(cancel))?;
        let _world_guard = self
            .owner
            .budget
            .reserve(super::capacity::input_bytes(source, assets)?)
            .map_err(budget::error)?;
        let scene = self.world.localize(source).map_err(|e| {
            CanvasRenderError::InvalidWorldCoordinates {
                reason: e.to_string(),
            }
        })?;
        let proof = || {
            source
                .objects
                .iter()
                .any(|o| o.lightmap.is_some())
                .then(|| {
                    capture_lightmap_bake_source(source, assets)
                        .ok()
                        .map(|p| p.proof)
                })
                .flatten()
        };
        self.prepare_with_proof::<true>(&scene, assets, proof, cancel, started)
    }
    fn prepare_with_proof<const STREAM: bool>(
        &self,
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        proof: impl FnOnce() -> Option<xor_asset::LightmapBakeSourceProof>,
        cancel: &AtomicBool,
        start: Instant,
    ) -> Result<PreparedSceneCpu, CanvasRenderError> {
        self.owner
            .context
            .ensure_available()
            .map_err(CanvasRenderError::GpuDeviceLost)?;
        cancel::checkpoint(Some(cancel))?;
        let remaining = self
            .owner
            .budget
            .limit_bytes()
            .saturating_sub(self.owner.budget.used_bytes());
        let mut reservation = self
            .owner
            .budget
            .reserve(remaining)
            .map_err(budget::error)?;
        let input_bytes = super::capacity::input_bytes(scene, assets)?;
        let limit = remaining.checked_sub(input_bytes).ok_or(
            CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "SceneCPU输入目录",
                required_bytes: input_bytes,
                max_bytes: remaining,
            },
        )?;
        let proof = proof();
        cancel::checkpoint(Some(cancel))?;
        let library = crate::production::validate_render_scene_assets_prepared(scene, assets)
            .map_err(|_| CanvasRenderError::SceneCpuPreparationInvalid {
                reason: "实际Scene/source依赖闭包未通过原cold资格",
            })?;
        cancel::checkpoint(Some(cancel))?;
        // 同一完整门已验证fine配对/网格及唯一键；这里只比较本请求更窄的联合额度。
        let terrains = super::sources::validated_terrains(assets, limit)?;
        let controls = super::super::terrain::control::validate_assets(assets)?;
        let lods = super::super::resources::plan_cpu_lods(&[], assets, self.lod)?;
        let meshes = assets
            .meshes
            .iter()
            .map(|m| (m.key.clone(), m.clone()))
            .collect();
        let sources = super::sources::CpuAssetSources {
            materials: library,
            meshes,
            terrains,
            controls,
            resolved_lods: lods,
        };
        let source_bytes = sources.clone_bytes();
        let input_bytes = input_bytes
            .checked_add(source_bytes)
            .ok_or(super::publication::invalid("来源目录容量溢出"))?;
        let limit = remaining.checked_sub(input_bytes).ok_or(
            CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "CPU输入与已验证来源目录",
                required_bytes: input_bytes,
                max_bytes: remaining,
            },
        )?;
        super::super::instances::validate_scene(scene)?;
        for o in &scene.objects {
            if let Some(key) = &o.mesh_asset {
                if !sources.meshes.contains_key(key) {
                    return Err(CanvasRenderError::InvalidSceneInstance {
                        object_id: o.id.clone(),
                        reason: "后台Scene几何必须来自实际同源有效模型，禁止退回Primitive",
                    });
                }
            }
        }
        let receivers = LightmapReceiverPlan::new_with_lods(
            scene,
            assets,
            proof,
            self.full_lightmap,
            self.lod,
        )?;
        let geometry_start = Instant::now();
        let mesh = build_scene_with_lightmaps::<STREAM>(
            scene,
            self.gizmo,
            &self.owner.primitives,
            SceneMeshAssetView {
                meshes: &sources.meshes,
                terrains: &sources.terrains,
                controls: &sources.controls,
                lods: &sources.resolved_lods,
                max_buffer_size: self.max_buffer_size,
                geometry_page_bytes: self.config.geometry_page_bytes,
                geometry_prepare_limit_bytes: limit,
                lod_enabled: self.lod,
                cancel: Some(cancel),
                joint_cpu_limit: Some(limit),
            },
            &sources.materials,
            self.storage,
            Some(&receivers),
        );
        cancel::checkpoint(Some(cancel))?;
        let mut mesh = mesh?;
        super::super::material_programs::AuthorMeshPrograms::preflight(&mesh, limit)?;
        super::super::material_programs::AuthorMeshPrograms::prepare(&mut mesh, self.storage)?;
        if self.indirect == super::super::visibility::IndirectIndexMode::GlobalFirstInstance {
            mesh.indirect_runs = super::super::mesh::IndirectBatchRuns::build(&mesh)?;
        }
        let geometry_ns = super::super::elapsed_ns(geometry_start);
        let mut instances = super::super::instances::PersistentInstances::default();
        instances.capture(scene, &mesh, self.gizmo);
        let bytes = budget::mesh_bytes(&mesh)
            .checked_add(instances.capacity_bytes())
            .ok_or(CanvasRenderError::SceneCpuPreparationInvalid {
                reason: "CPU实例目录容量溢出",
            })?;
        let geometry_lease = reservation.lease(bytes).map_err(budget::error)?;
        let input_lease = reservation.lease(input_bytes).map_err(budget::error)?;
        let scene = scene.clone();
        let assets = assets.clone();
        cancel::checkpoint(Some(cancel))?;
        let receipt = SceneCpuWorkerReceipt {
            allocation_id: geometry_lease.id(),
            total_cpu_ns: super::super::elapsed_ns(start),
            geometry_cpu_ns: geometry_ns,
            geometry_paging_cpu_ns: mesh.geometry_paging_cpu_ns,
        };
        Ok(PreparedSceneCpu {
            profile: self.clone(),
            scene,
            assets,
            sources,
            instances,
            lightmap: proof,
            mesh,
            geometry_lease,
            _input_lease: input_lease,
            receipt,
        })
    }
}
