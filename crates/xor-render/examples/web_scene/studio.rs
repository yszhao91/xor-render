//! 演示作者输入：复用XSL编译、HDR导入与原生产资产；不拥有第二套Shader/PSO缓存。
use std::sync::Arc;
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
}

impl StudioInputs {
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
