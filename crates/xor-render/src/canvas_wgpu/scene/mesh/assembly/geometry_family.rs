//! 物理网格按key/revision共享；链引用只选择已获准实际范围，不生成新来源实例。
pub(super) use super::geometry_capacity::{check_gizmo, overflow};
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use crate::canvas_wgpu::scene::mesh::lod::LodGeometryPlan;
use crate::canvas_wgpu::scene::visibility::lod::LodError;
use crate::production::ResolvedMeshLodChain;
use xor_math::Mat4;

pub(super) struct GeometryFamily {
    pub(super) terrain: Option<(crate::production::RenderTerrainGridAsset, Vec<u32>)>,
    pub(super) levels: Vec<GeometrySlice>,
    pub(super) minimum: [f32; 3],
    pub(super) maximum: [f32; 3],
    pub(super) error_first: u32,
    pub(super) error_count: u32,
}

pub(super) struct GeometryFamilies {
    page_bytes: u64,
    physical: HashMap<(String, u64, Option<String>), GeometrySlice>,
    families: HashMap<(String, u64, Option<String>), GeometryFamily>,
}

impl GeometryFamilies {
    pub(super) fn new(page_bytes: u64) -> Self {
        Self {
            page_bytes,
            physical: HashMap::new(),
            families: HashMap::new(),
        }
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "同次冷几何计划显式借用原额度、LOD与actor来源身份"
    )]
    pub(super) fn get_or_append(
        &mut self,
        output: &mut SceneMesh,
        base: &RenderMeshAsset,
        resolved: Option<&ResolvedMeshLodChain>,
        terrain: Option<&crate::production::RenderTerrainGridAsset>,
        limit: u64,
        enabled: bool,
        object_id: &str,
        scene_index: usize,
        cancel: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<&GeometryFamily, CanvasRenderError> {
        if base
            .submeshes
            .iter()
            .any(|s| !s.primitive.is_surface() || s.primitive.contour_mask().is_some())
            && (resolved.is_some_and(|r| r.meshes().len() > 1) || terrain.is_some())
        {
            return Err(CanvasRenderError::UnsupportedNativePrimitive {
                feature: "原生线/来源轮廓不接受LOD简化或地形替代",
            });
        }
        let actor = base.animation.as_ref().map(|_| object_id.to_owned());
        if actor.is_some() && enabled && resolved.is_some_and(|c| c.meshes().len() > 1) {
            return Err(crate::canvas_wgpu::scene::skinning::budget::invalid(
                "当前动态源不支持skinned LOD，不能静默用rest层",
            ));
        }
        let identity = (base.key.clone(), base.revision, actor.clone());
        let resolved = resolved.filter(|_| enabled);
        if !self.families.contains_key(&identity) {
            let meshes = resolved.map_or(std::slice::from_ref(base), |chain| chain.meshes());
            let mut levels = Vec::with_capacity(meshes.len());
            for mesh in meshes {
                let key = (mesh.key.clone(), mesh.revision, actor.clone());
                if !self.physical.contains_key(&key) {
                    crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
                    let plan = LodGeometryPlan::new_cancellable(
                        [mesh],
                        [output.vertices.len() as u64, output.indices.len() as u64],
                        limit,
                        cancel,
                    )
                    .map_err(lod_error)?;
                    let geometry = plan.geometries.into_iter().next().expect("单个网格纯计划");
                    debug_assert_eq!(geometry.vertices.start as usize, output.vertices.len());
                    super::super::geometry::append_imported_vertices_cancellable(
                        &mut output.vertices,
                        &geometry.source,
                        Mat4::IDENTITY,
                        [1.0; 4],
                        cancel,
                    )?;
                    std::sync::Arc::get_mut(&mut output.skinning)
                        .expect("冷来源尚未共享")
                        .append(mesh, object_id, scene_index, geometry.vertices.start, limit)?;
                    output.indices.extend(geometry.indices);
                    debug_assert_eq!(output.vertices.len() as u32, plan.vertex_count);
                    debug_assert_eq!(output.indices.len() as u32, plan.index_count);
                    debug_assert_eq!(
                        std::mem::size_of_val(output.vertices.as_slice()) as u64,
                        plan.required_vertex_bytes
                    );
                    debug_assert_eq!(
                        std::mem::size_of_val(output.indices.as_slice()) as u64,
                        plan.required_index_bytes
                    );
                    let submeshes = geometry
                        .submeshes
                        .into_iter()
                        .zip(&mesh.submeshes)
                        .map(|(planned, original)| GeometrySubmesh {
                            primitive: original.primitive,
                            indices: planned.triangles,
                            edge_indices: planned.edges,
                            owner_edge_depth: super::helpers::owner_edges::has_flat_surface_owner(
                                mesh, original,
                            ),
                            material_slot: planned.material_slot as usize,
                            default_material: original.default_material.clone(),
                            uv1_available: original.uv1_available,
                            tangent_tex_coord: original.tangent_tex_coord,
                            volume_transform: original.volume_transform,
                            vertex_base: geometry.vertices.start,
                        })
                        .collect();
                    self.physical
                        .insert(key.clone(), GeometrySlice { submeshes });
                }
                levels.push(self.physical[&key].clone());
            }
            let [minimum, maximum] = if enabled {
                resolved.map_or_else(
                    || local_bounds(base.vertices.iter().map(|v| v.position)),
                    |chain| chain.local_bounds(),
                )
            } else {
                [[0.0; 3]; 2]
            };
            let errors = resolved.map_or(&[0.0][..], |chain| chain.geometric_errors());
            let error_first = if enabled {
                append_errors(output, errors)?
            } else {
                0
            };
            let mut family = GeometryFamily {
                terrain: None,
                levels,
                minimum,
                maximum,
                error_first,
                error_count: u32::try_from(errors.len()).map_err(|_| overflow())?,
            };
            if let Some(pair) = terrain.filter(|_| enabled) {
                let vertex_base = self.physical[&identity]
                    .submeshes
                    .first()
                    .ok_or_else(overflow)?
                    .vertex_base;
                if resolved.is_some() {
                    return Err(overflow());
                }
                family.install_terrain(
                    output,
                    pair,
                    vertex_base,
                    self.page_bytes,
                    limit,
                    cancel,
                )?;
            }
            self.families.insert(identity.clone(), family);
        }
        Ok(&self.families[&identity])
    }
}

impl GeometryFamily {
    pub(super) fn primitive(
        output: &mut SceneMesh,
        shape: CanvasSceneShape,
        primitives: &PrimitiveMeshes,
        assets: &SceneMeshAssetView<'_>,
    ) -> Result<Self, CanvasRenderError> {
        let mesh = primitives.get(shape);
        super::geometry_capacity::check_primitive(
            output,
            shape,
            mesh,
            assets.geometry_prepare_limit_bytes,
        )?;
        let slice = append_geometry(output, shape, None, primitives);
        let [minimum, maximum] = if assets.lod_enabled {
            local_bounds(mesh.0.iter().map(|v| v.position))
        } else {
            [[0.0; 3]; 2]
        };
        Ok(Self {
            terrain: None,
            levels: vec![slice],
            minimum,
            maximum,
            error_first: if assets.lod_enabled {
                append_errors(output, &[0.0])?
            } else {
                0
            },
            error_count: 1,
        })
    }
}

fn append_errors(output: &mut SceneMesh, errors: &[f32]) -> Result<u32, CanvasRenderError> {
    let start = u32::try_from(output.lod.errors.len()).map_err(|_| overflow())?;
    let count = u32::try_from(errors.len()).map_err(|_| overflow())?;
    start.checked_add(count).ok_or_else(overflow)?;
    output
        .lod
        .errors
        .extend(errors.iter().map(|&error| LodError {
            value: [error, 0.0, 0.0, 0.0],
        }));
    Ok(start)
}

fn local_bounds(vertices: impl Iterator<Item = [f32; 3]>) -> [[f32; 3]; 2] {
    let mut minimum = [f32::INFINITY; 3];
    let mut maximum = [f32::NEG_INFINITY; 3];
    for point in vertices {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(point[axis]);
            maximum[axis] = maximum[axis].max(point[axis]);
        }
    }
    [minimum, maximum]
}

fn lod_error(error: crate::production::RenderMeshLodValidationError) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_lod_geometry".into(),
        reason: match error {
            crate::production::RenderMeshLodValidationError::CapacityExceeded => {
                "LOD完整几何超过准备额度或u32范围"
            }
            crate::production::RenderMeshLodValidationError::CapacityOverflow => {
                "LOD实际几何容量算术溢出"
            }
            _ => "LOD共享几何计划不合法",
        },
    }
}
