//! 严格producer与缓存miss共享同一次捕获、配方目录和提交前证明核验。
use super::*;
use artifact_cache::ArtifactOutput;
pub(super) struct ProduceRequest<'a> {
    pub importer: &'a dyn AssetImporter,
    pub path: &'a Path,
    pub options: &'a ImportOptions,
    pub root: &'a Path,
    pub before: (u64, [u8; 32]),
    pub roles: Option<&'a TextureRoleImportRequest>,
    pub source_limit: u64,
    pub retained: u64,
}
impl ImportPipeline {
    pub(super) fn produce_cook(&self, r: ProduceRequest<'_>) -> XorResult<ArtifactOutput> {
        let Some(request) = r.roles else {
            return source_proof::import_verified_retained(
                r.importer,
                r.path,
                r.options,
                r.root,
                r.source_limit,
                Some(r.before),
                r.retained,
            )
            .map(|primary| ArtifactOutput {
                primary,
                roles: Vec::new(),
            });
        };
        let expected = request.resolved_recipes(r.options)?;
        let output = r
            .importer
            .import_texture_roles(r.path, r.options, r.root, request)?;
        let proof = output
            .primary
            .source_proof
            .as_ref()
            .ok_or_else(|| xor_base::XorError::message("用途Cook缺少同源捕获证明"))?;
        if r.before != (proof.main.bytes, proof.main.sha256) {
            return Err(xor_base::XorError::message("用途Cook捕获主源已改变"));
        }
        verify_imported_source_proof(r.root, r.path, proof, r.source_limit)?;
        if output.roles.len() != expected.len()
            || output
                .roles
                .iter()
                .zip(&expected)
                .any(|(v, r)| v.recipe != *r)
        {
            return Err(xor_base::XorError::message("实际用途目录与准入请求不同"));
        }
        crate::TexturePayload::validate_encoded(&output.primary.data)?;
        for role in &output.roles {
            role_cook::validate_role(role.recipe, &role.data)?;
        }
        Ok(ArtifactOutput {
            primary: output.primary,
            roles: output.roles,
        })
    }
}
