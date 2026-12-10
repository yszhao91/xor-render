//! 演示作者输入：复用XSL编译、HDR导入与原生产资产；不拥有第二套Shader/PSO缓存。
use std::sync::Arc;
#[path = "instances.rs"]
mod instances;
#[path = "material_board.rs"]
mod material_board;
#[path = "model.rs"]
mod model;
#[derive(Clone, Copy, Default)]
enum Selection {
    #[default]
    Lab,
    Model,
    Instances(usize),
    Board(material_board::Board),
}
use xor_render::{
    canvas_scene::{CanvasSceneEnvironment, CanvasSceneSnapshot, EnvironmentMode},
    production::{
        RenderAssetSnapshot, RenderEnvironmentAsset, RenderMaterialAsset, RenderMaterialTextures,
    },
};

#[cfg(any(not(target_arch = "wasm32"), test))]
pub const DEFAULT_XSL: &str = include_str!("assets/studio.xsl");

#[derive(Clone, Default)]
pub(super) struct StudioInputs {
    pub assets: RenderAssetSnapshot,
    pub environment: CanvasSceneEnvironment,
    program: Option<Arc<xor_asset::ReadyMaterialProgram>>,
    source: String,
    revision: u64,
    model: Option<Arc<model::ImportedModel>>,
    selection: Selection,
    comparison_disabled: bool,
    decoded_payloads: u64,
}

impl StudioInputs {
    pub fn load_model(&mut self, bytes: &[u8]) -> Result<serde_json::Value, String> {
        let digest = model::digest(bytes)?;
        if let Some(old) = self.model.as_ref().filter(|old| old.digest == digest) {
            self.selection = Selection::Model;
            return Ok(old.receipt(true));
        }
        let revision = self.next_revision()?;
        let candidate = model::ImportedModel::load(bytes, revision, digest)?;
        let count = self
            .decoded_payloads
            .checked_add(1)
            .ok_or("模型解码计数已耗尽")?;
        let receipt = candidate.receipt(false);
        self.model = Some(Arc::new(candidate));
        self.selection = Selection::Model;
        self.decoded_payloads = count;
        self.revision = revision;
        Ok(receipt)
    }

    pub fn select_scene(&mut self, scene: &str) -> Result<(), String> {
        self.selection = match scene {
            "lab" => Selection::Lab,
            "model" if self.model.is_some() => Selection::Model,
            name if instances::side(name).is_some() => {
                Selection::Instances(instances::side(name).expect("已核场景"))
            }
            "model" => return Err("须先加载真实模型payload".into()),
            name => Selection::Board(material_board::Board::parse(name).ok_or("未知展示场景")?),
        };
        Ok(())
    }

    pub fn model_active(&self) -> bool {
        matches!(self.selection, Selection::Model)
    }
    pub fn xsl_editable(&self) -> bool {
        matches!(self.selection, Selection::Lab)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn comparison(&mut self, enabled: bool) {
        self.comparison_disabled = !enabled;
    }
    pub fn camera_offset_y(&self) -> f32 {
        match self.selection {
            Selection::Model => -0.5,
            Selection::Board(board) => board.center_y() - 0.5,
            Selection::Lab | Selection::Instances(_) => 0.,
        }
    }
    #[cfg(target_arch = "wasm32")]
    pub fn material_report(&self) -> serde_json::Value {
        if let Selection::Board(board) = self.selection {
            serde_json::json!({"board":format!("{board:?}"),"enabled":!self.comparison_disabled,
                "sphere_radius_m":if board==material_board::Board::Matrix {0.5}else{0.72},
                "center_m":[0.,board.center_y(),0.],"materials":self.assets.materials.iter().map(|m|serde_json::json!({"key":m.key,"label":m.label,"surface":m.surface,"textures":m.textures})).collect::<Vec<_>>(),
                "normal_source":(board==material_board::Board::Normal).then_some("Khronos ToyCar / 原法线槽、原mip与采样合同"),
                "shared_meshes":self.assets.meshes.len()})
        } else if let Selection::Instances(side) = self.selection {
            serde_json::json!({"instances":side * side,"unique_meshes":self.assets.meshes.len(),
                "materials":self.assets.materials.len(),"cube_edge_m":1.,"spacing_m":1.5,
                "width_m":(side-1) as f32 * 1.5 + 1.,"scope":"作者目录计数；GPU结果见生产诊断，不代表HISM效率验收"})
        } else {
            serde_json::Value::Null
        }
    }
    pub fn model_diagnostics(&self) -> serde_json::Value {
        let limits = super::model_payload::limits();
        serde_json::json!({"active":self.model_active(),"decoded_payloads":self.decoded_payloads,
            "input_limit_bytes":limits.max_output_bytes,"working_limit_bytes":limits.max_working_bytes,
            "loaded":self.model.as_ref().map(|m|serde_json::json!({"digest":m.digest,"payload_bytes":m.payload_bytes,
                "vertices":m.prepared.report["vertices"],"triangles":m.prepared.report["triangles"],
                "materials":m.prepared.assets.materials.len(),"images":m.prepared.assets.textures.len(),
                "logical_asset_bytes":m.logical_asset_bytes}))})
    }
    /// 语法/IR错误在候选上返回，不修改现有程序。相同作者源码直接复用原Core Arc。
    pub fn apply_xsl(&mut self, source: &str) -> Result<serde_json::Value, String> {
        let reused = self.program.is_some() && self.source == source;
        if !reused {
            let program =
                xor_xsl::compile_xsl(source, "studio.xsl").map_err(|error| error.to_string())?;
            self.program = Some(xor_asset::ReadyMaterialProgram::from_surface(program));
            self.source = source.into();
        }
        let program = self
            .program
            .as_ref()
            .and_then(|value| value.surface())
            .ok_or("XSL未产生表面程序")?;
        Ok(
            serde_json::json!({"source_bytes":source.len(), "reused_source":reused,
            "digest":program.digest().iter().map(|byte|format!("{byte:02x}")).collect::<String>(),
            "compiler":xor_xsl::compiler_fingerprint(), "stage":"validated_surface_artifact"}),
        )
    }

    pub fn load_environment(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() > 4 * 1024 * 1024 {
            return Err("演示HDR编码输入超过4MiB；请使用随例1K源".into());
        }
        let payload = xor_asset::EnvironmentImporter::load_payload_bytes(
            bytes,
            &Default::default(),
            &Default::default(),
        )
        .map_err(|error| error.to_string())?;
        let revision = self.next_revision()?;
        let asset =
            RenderEnvironmentAsset::from_payload("public-studio", "environment", revision, payload)
                .map_err(|error| error.to_string())?;
        let environment = CanvasSceneEnvironment {
            mode: EnvironmentMode::HdrIbl,
            asset_key: Some(asset.asset_key().clone()),
            ..Default::default()
        };
        environment.validate().map_err(|error| error.to_string())?;
        self.assets.environments = vec![asset];
        self.environment = environment;
        self.revision = revision;
        Ok(())
    }

    /// 参数改变只更新材质输入；程序Arc不变时不人为制造新Shader产物。
    pub fn bind(&mut self, scene: &mut CanvasSceneSnapshot) -> Result<(), String> {
        scene.environment = self.environment.clone();
        if let Selection::Instances(side) = self.selection {
            return instances::bind(side, scene, &mut self.assets);
        }
        if let Selection::Board(board) = self.selection {
            return board.bind(
                self.comparison_disabled,
                scene,
                &mut self.assets,
                self.model.as_ref().map(|m| &m.prepared.assets),
            );
        }

        if self.model_active() {
            let model = self.model.as_ref().ok_or("模型模式没有已验证来源")?;
            scene.objects = model.prepared.objects();
            let environments = std::mem::take(&mut self.assets.environments);
            // 顶点/索引/每级像素都是原Arc；这里只复制有限目录，不复制大块像素。
            self.assets = model.prepared.assets.clone();
            self.assets.environments = environments;
            return Ok(());
        }
        if !self.assets.meshes.is_empty() {
            let environments = std::mem::take(&mut self.assets.environments);
            self.assets = RenderAssetSnapshot {
                environments,
                ..Default::default()
            };
        }
        let Some(program) = &self.program else {
            return Ok(());
        };
        let program = program.clone();
        let mut materials = Vec::new();
        let mut changed = false;
        let revision = self.revision.checked_add(1);
        // 本例前两个作者对象为立方体/球，末尾接影地面沿原内建材质，不套程序。
        for (index, object) in scene.objects.iter_mut().take(2).enumerate() {
            let key = format!("studio-material-{index}");
            let old = self.assets.materials.get(index);
            let same = old.is_some_and(|old| {
                old.key == key
                    && old.surface == object.material.inline_surface
                    && old
                        .program
                        .as_ref()
                        .is_some_and(|old| Arc::ptr_eq(old, &program))
            });
            let material = if same {
                old.expect("已核同一材质").clone()
            } else {
                changed = true;
                RenderMaterialAsset {
                    named_parameters: Default::default(),
                    key: key.clone(),
                    revision: revision.ok_or("演示资产修订已耗尽，请重新创建场景")?,
                    label: format!("Studio XSL {index}"),
                    surface: object.material.inline_surface.clone(),
                    textures: RenderMaterialTextures::default(),
                    program: Some(program.clone()),
                }
            };
            object.material.use_inline = false;
            object.material.slots = vec![key];
            materials.push(material);
        }
        if changed || self.assets.materials.len() != materials.len() {
            self.assets.materials = materials;
            self.revision = revision.ok_or("演示资产修订已耗尽，请重新创建场景")?;
        }
        Ok(())
    }

    fn next_revision(&self) -> Result<u64, String> {
        self.revision
            .checked_add(1)
            .ok_or_else(|| "演示资产修订已耗尽，请重新创建场景".into())
    }
}

#[cfg(test)]
#[path = "studio_tests.rs"]
mod tests;
