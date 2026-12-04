//! 同heightfield来源的fine网格/16模板冷配对；原mesh不能静默换掉高度语义。
use super::{mesh, validation::error, TerrainGridSettings};
use crate::production::RenderMeshAsset;
use std::{ops::Range, sync::Arc};
use xor_asset::HeightfieldPayload;
use xor_base::XorResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainGeometryChoice {
    pub choice: u32,
    pub indices: Range<u32>,
}
#[derive(Debug, Clone)]
pub struct TerrainPatch {
    pub origin: [u32; 2],
    pub neighbors: [u32; 4],
    pub minimum: [f32; 3],
    pub maximum: [f32; 3],
    pub errors: Vec<f32>,
    pub choices: Vec<TerrainGeometryChoice>,
}
#[derive(Debug)]
struct Compiled {
    source: Arc<HeightfieldPayload>,
    patches: Vec<TerrainPatch>,
    coarse_templates: Arc<[u32]>,
    expanded_index_count: u32,
    fine_digest: [u8; 32],
    working_bytes: u64,
}
/// 全驻留首层配对。所有模板是source派生，不能伪造作者LOD或逐帧重建顶点。
#[derive(Debug, Clone)]
pub struct RenderTerrainGridAsset {
    mesh_key: String,
    mesh_revision: u64,
    revision: u64,
    size: [f32; 3],
    settings: TerrainGridSettings,
    compiled: Arc<Compiled>,
}
impl PartialEq for RenderTerrainGridAsset {
    fn eq(&self, other: &Self) -> bool {
        self.mesh_key == other.mesh_key
            && self.mesh_revision == other.mesh_revision
            && self.revision == other.revision
            && self.size == other.size
            && self.settings == other.settings
            && Arc::ptr_eq(&self.compiled, &other.compiled)
    }
}
impl RenderTerrainGridAsset {
    /// 全pure构建成功再返回一组Mesh/pair；失败不会接入原Renderer。
    pub fn from_heightfield(
        key: String,
        revision: u64,
        source: Arc<HeightfieldPayload>,
        size: [f32; 3],
        settings: TerrainGridSettings,
        limit: u64,
    ) -> XorResult<(RenderMeshAsset, Self)> {
        settings.validate().map_err(|e| error(&e.to_string()))?;
        if revision == 0
            || key.trim().is_empty()
            || size.iter().any(|v| !v.is_finite() || *v <= 0.0)
            || !(source.width() - 1).is_multiple_of(settings.chunk_cells)
            || !(source.height() - 1).is_multiple_of(settings.chunk_cells)
        {
            return Err(error("地形key/尺寸/整分块来源无效"));
        }
        super::cold_budget::preflight(&source, settings, limit)?;
        let mesh = mesh::build(
            &source,
            size,
            settings.chunk_cells,
            key.clone(),
            revision,
            limit,
        )?;
        let (patches, coarse_templates, expanded_index_count, work) =
            super::compile::compile(&source, &mesh, settings, limit)?;
        let result = Self {
            mesh_key: key,
            mesh_revision: revision,
            revision,
            size,
            settings,
            compiled: Arc::new(Compiled {
                source,
                patches,
                coarse_templates: coarse_templates.into(),
                expanded_index_count,
                fine_digest: mesh::digest(&mesh),
                working_bytes: work,
            }),
        };
        Ok((mesh, result))
    }
    /// 原包已经借字节验证fine mesh；只创建额外模板/patch，不复制原mesh。
    pub(in crate::production) fn from_validated_mesh(
        mesh: &RenderMeshAsset,
        source: Arc<HeightfieldPayload>,
        size: [f32; 3],
        settings: TerrainGridSettings,
        limit: u64,
    ) -> XorResult<Self> {
        super::cold_budget::preflight(&source, settings, limit)?;
        let (patches, coarse_templates, expanded_index_count, working_bytes) =
            super::compile::compile(&source, mesh, settings, limit)?;
        Ok(Self {
            mesh_key: mesh.key.clone(),
            mesh_revision: mesh.revision,
            revision: mesh.revision,
            size,
            settings,
            compiled: Arc::new(Compiled {
                source,
                patches,
                coarse_templates: coarse_templates.into(),
                expanded_index_count,
                fine_digest: mesh::digest(mesh),
                working_bytes,
            }),
        })
    }
    /// 模板与patch目录的实际保留费用；source/fine由原bank独立去重计费。
    pub fn derived_bytes(&self) -> u64 {
        self.compiled.coarse_templates.len() as u64 * 4
            + self.compiled.patches.capacity() as u64 * std::mem::size_of::<TerrainPatch>() as u64
            + self
                .compiled
                .patches
                .iter()
                .map(|p| {
                    p.errors.capacity() as u64 * 4
                        + p.choices.capacity() as u64
                            * std::mem::size_of::<TerrainGeometryChoice>() as u64
                })
                .sum::<u64>()
            + std::mem::size_of::<Compiled>() as u64
            + 32
    }
    /// 借尺寸/settings的分配前上界；不读取/复制高度或三角。
    pub(in crate::production) fn derived_bound(
        width: u32,
        height: u32,
        settings: TerrainGridSettings,
    ) -> XorResult<u64> {
        settings.validate().map_err(|e| error(&e.to_string()))?;
        if width < 3
            || height < 3
            || width > 4097
            || height > 4097
            || !(width - 1).is_multiple_of(settings.chunk_cells)
            || !(height - 1).is_multiple_of(settings.chunk_cells)
        {
            return Err(error("地形源尺寸/分块无效"));
        }
        let count = u64::from((width - 1) / settings.chunk_cells)
            * u64::from((height - 1) / settings.chunk_cells);
        let extra = super::templates::maximum_words(settings)? * 4;
        count
            .checked_mul(
                std::mem::size_of::<TerrainPatch>() as u64
                    + u64::from(settings.maximum_level() + 1)
                        * (4 + 16 * std::mem::size_of::<TerrainGeometryChoice>() as u64),
            )
            .and_then(|n| n.checked_add(extra))
            .and_then(|n| n.checked_add(std::mem::size_of::<Compiled>() as u64 + 32))
            .ok_or_else(|| error("地形派生容量溢出"))
    }
    pub fn mesh_key(&self) -> &str {
        &self.mesh_key
    }
    /// 当前作者key的实际String容量，仅用于冷持有域计量。
    pub fn mesh_key_capacity_bytes(&self) -> u64 {
        self.mesh_key.capacity() as u64
    }
    pub fn mesh_revision(&self) -> u64 {
        self.mesh_revision
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn size(&self) -> [f32; 3] {
        self.size
    }
    pub fn settings(&self) -> TerrainGridSettings {
        self.settings
    }
    pub fn source(&self) -> &Arc<HeightfieldPayload> {
        &self.compiled.source
    }
    pub fn patches(&self) -> &[TerrainPatch] {
        &self.compiled.patches
    }
    /// 原点块的唯一相对模板，行距与原高程图一致；分页可转为块内行距。
    pub fn coarse_templates(&self) -> &[u32] {
        &self.compiled.coarse_templates
    }
    /// 按块完整展开时的索引数；实际GPU容量取决于物理页模板及细层布局。
    pub fn expanded_index_count(&self) -> u32 {
        self.compiled.expanded_index_count
    }
    /// 不分配整图Vec，逐patch恢复原绝对索引；构造已证明所有偏移在fine u32域。
    pub fn expanded_indices(&self) -> impl Iterator<Item = u32> + '_ {
        let width = self.compiled.source.width();
        self.compiled.patches.iter().flat_map(move |patch| {
            // cold_budget已核width*height≤u32，patch.origin和模板都在该矩形内。
            let origin = patch.origin[1] * width + patch.origin[0];
            self.compiled
                .coarse_templates
                .iter()
                .map(move |index| origin + *index)
        })
    }
    pub fn working_bytes(&self) -> u64 {
        self.compiled.working_bytes
    }
    /// 当前compiled目录真实保留容量，不含另由mesh持有的fine几何或height源。
    /// 仅冷任务联合准入读取：同compiled clone的patch地址相同，不重新编译或按GPU展开索引收费。
    pub fn compiled_directory_capacity_bytes(&self) -> XorResult<u64> {
        let mut bytes = (std::mem::size_of::<Compiled>() as u64)
            .checked_add(
                (self.compiled.patches.capacity() as u64)
                    .checked_mul(std::mem::size_of::<TerrainPatch>() as u64)
                    .ok_or_else(|| error("地形compiled目录容量溢出"))?,
            )
            .and_then(|n| {
                (self.compiled.coarse_templates.len() as u64)
                    .checked_mul(4)
                    .and_then(|templates| n.checked_add(templates))
            })
            .ok_or_else(|| error("地形compiled目录容量溢出"))?;
        for patch in &self.compiled.patches {
            bytes = bytes
                .checked_add(
                    (patch.choices.capacity() as u64)
                        .checked_mul(std::mem::size_of::<TerrainGeometryChoice>() as u64)
                        .ok_or_else(|| error("地形choice目录容量溢出"))?,
                )
                .and_then(|n| {
                    (patch.errors.capacity() as u64)
                        .checked_mul(4)
                        .and_then(|errors| n.checked_add(errors))
                })
                .ok_or_else(|| error("地形compiled目录容量溢出"))?;
        }
        Ok(bytes)
    }
    pub fn validate_against_mesh(&self, mesh: &RenderMeshAsset, limit: u64) -> XorResult<()> {
        self.settings
            .validate()
            .map_err(|e| error(&e.to_string()))?;
        if self.working_bytes() > limit
            || mesh.key != self.mesh_key
            || mesh.revision != self.mesh_revision
            || mesh.animation.is_some()
            || mesh.uv1.is_some()
            || mesh.submeshes.iter().any(|s| s.volume_transform.is_some())
            || mesh.submeshes.len() != self.patches().len()
            || mesh::digest(mesh) != self.compiled.fine_digest
        {
            return Err(error("地形来源/修订/fine网格不匹配"));
        }
        mesh.validate().map_err(|e| error(&e.to_string()))
    }
}
