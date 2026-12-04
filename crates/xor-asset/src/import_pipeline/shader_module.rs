use super::*;
use crate::importers::shader_module::ShaderModuleImporter;
use crate::shader_module_asset::{
    CookedShaderModule, ModuleCompileReport, ModuleCompileRequest, ModuleLibraryLinkRecipe,
    ModuleLibraryRecipe, wire,
};

impl ImportPipeline {
    /// 显式Module用途沿原Cook事务检查；不注册普通Shader、不保留IR或制造GPU Ready。
    /// path由原项目目录解析；同次证明仍核项目域、真实字节和成功修订。
    pub fn cook_shader_module(
        &self,
        path: &Path,
        request: &ModuleCompileRequest,
    ) -> XorResult<CookedShaderModule> {
        let importer = ShaderModuleImporter::new(*request, path)?;
        self.cook_module_with(path, request, importer)
    }

    /// 固定使用原Module的Cook事务，将同次解析的Library实源显式交给Importer。
    pub fn cook_shader_module_linked(
        &self,
        path: &Path,
        request: &ModuleCompileRequest,
        recipe: ModuleLibraryRecipe,
        library_path: std::path::PathBuf,
    ) -> XorResult<CookedShaderModule> {
        let sources = vec![(recipe.library_asset_id, library_path)];
        self.cook_shader_module_linked_libraries(path, request, recipe.into(), sources)
    }

    /// 同一资产 Cook 事务接受真实目录解析的全部作者；每个 ID 只可绑定一次。
    pub fn cook_shader_module_linked_libraries(
        &self,
        path: &Path,
        request: &ModuleCompileRequest,
        recipe: ModuleLibraryLinkRecipe,
        sources: Vec<(AssetId, std::path::PathBuf)>,
    ) -> XorResult<CookedShaderModule> {
        let importer = ShaderModuleImporter::linked(*request, path, recipe, sources)?;
        self.cook_module_with(path, request, importer)
    }

    fn cook_module_with(
        &self,
        path: &Path,
        request: &ModuleCompileRequest,
        importer: ShaderModuleImporter,
    ) -> XorResult<CookedShaderModule> {
        let options = importer.options();
        let result = self.execute_cook_with_importer(
            cook_execute::CookRequest {
                asset_id: request.asset_id,
                path,
                options: &options,
                profile: "xor-shader/module-check/1",
                max_source_bytes: wire::MAX_SOURCE_BYTES
                    .min(request.limits.max_source_bytes as u64),
                roles: None,
                reuse: true,
            },
            &importer,
        )?;
        Ok(importer.cooked(result.imported))
    }
    /// 只检查时丢弃已证明生成源；同一Cook算法、修订与Proof不再执行第二次。
    pub fn check_shader_module(
        &self,
        path: &Path,
        request: &ModuleCompileRequest,
    ) -> XorResult<ModuleCompileReport> {
        self.cook_shader_module(path, request)
            .map(CookedShaderModule::into_report)
    }
}
