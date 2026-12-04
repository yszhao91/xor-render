//! 唯一冷执行事务；缓存只是实际wire来源，发布/修订仍由publish_cook负责。
use super::*;
use artifact_cache::{ArtifactOutput, ReadRequest, WriteRequest};
use xor_base::XorError;
pub(super) struct CookRequest<'a> {
    pub asset_id: AssetId,
    pub path: &'a Path,
    pub options: &'a ImportOptions,
    pub profile: &'a str,
    pub max_source_bytes: u64,
    pub roles: Option<&'a TextureRoleImportRequest>,
    pub reuse: bool,
}
impl ImportPipeline {
    pub(super) fn execute_cook(&self, r: CookRequest<'_>) -> XorResult<TextureRoleCookResult> {
        let importer = self
            .find_importer(r.path)
            .ok_or_else(|| XorError::message("Cook无导入器"))?;
        self.execute_cook_with_importer(r, importer.as_ref())
    }
    // 显式用途仅更换实际Importer；源证明、cache和原子发布仍走唯一执行器。
    pub(super) fn execute_cook_with_importer(
        &self,
        r: CookRequest<'_>,
        importer: &dyn AssetImporter,
    ) -> XorResult<TextureRoleCookResult> {
        if r.profile.is_empty() || r.max_source_bytes == 0 {
            return Err(XorError::message("Cook配方或主源限额无效"));
        }
        let normalized = importer.normalize_options(r.options)?;
        let options = normalized.as_ref();
        let expected = r
            .roles
            .map(|v| v.resolved_recipes(options))
            .transpose()?
            .unwrap_or_default();
        let started = web_time::Instant::now();
        // 源不可读必须直接失败，不能拿磁盘cache制造Ready。
        let before = fingerprint::source_info(r.path, r.max_source_bytes)?;
        let root = self.source_project_root(r.path);
        // Mutex覆盖读pin、same-worker执行及冷GC；返回wire为独立Vec，不再依赖磁盘文件寿命。
        let mut guard = self.artifact_cache.as_ref().map(|cache| cache.lock());
        // 持原同Cook写锁后读作者成功票据；派生目录不能自己删减依赖后宣布proof权威。
        let author_receipt = self
            .version_manager
            .lock()
            .get(&r.asset_id)
            .and_then(|info| info.content_hash.clone());
        let resident = guard.as_ref().map_or(0, |cache| cache.resident_bytes());
        let mut limits = importer.cook_artifact_read_limits();
        // 冷index shadow/编码/去重目录的保守逻辑临时费；实际producer仅持原resident一次。
        // 不是BTree节点分配器/RSS精确值，不提高原joint上限。
        limits.retained_source_bytes = limits
            .retained_source_bytes
            .checked_add(
                resident
                    .checked_mul(8)
                    .ok_or_else(|| XorError::message("缓存冷目录临时容量溢出"))?,
            )
            .ok_or_else(|| XorError::message("缓存目录retained容量溢出"))?;
        if let Some(request) = r.roles {
            limits.max_joint_bytes = limits.max_joint_bytes.min(request.limits.max_working_bytes);
            limits.max_wire_bytes = limits.max_wire_bytes.min(request.limits.max_decoded_bytes);
            limits.retained_source_bytes = limits
                .retained_source_bytes
                .checked_add(request.retained_source_bytes)
                .ok_or_else(|| XorError::message("Cook retained容量溢出"))?;
        }
        let key = if r.reuse && guard.as_ref().is_some_and(|cache| cache.enabled()) {
            let attempt = (|| {
                let Some(producer) = importer.cook_artifact_fingerprint(options)? else {
                    return Ok(None);
                };
                let main = source_proof::cache_main(&root, r.path, before)?;
                Ok::<_, XorError>(Some((
                    artifact_cache::artifact_key(
                        producer,
                        &main,
                        r.profile,
                        options,
                        r.roles.is_some(),
                    ),
                    main,
                )))
            })();
            match attempt {
                Ok(key) => key,
                Err(e) => {
                    if let Some(cache) = &mut guard {
                        cache.note_error(e);
                    }
                    None
                }
            }
        } else {
            None
        };
        let mut previous = Vec::new();
        let cached = if let (Some(cache), Some((key, _))) = (&mut guard, &key) {
            cache.lookup(ReadRequest {
                key,
                importer,
                root: &root,
                path: r.path,
                options,
                profile: r.profile,
                role_output: r.roles.is_some(),
                source_limit: r.max_source_bytes,
                before,
                recipes: &expected,
                author_receipt: author_receipt.as_deref(),
                limits,
            })
        } else {
            None
        };
        let save_cache = cached.as_ref().is_none_or(|found| found.missing);
        let output = match cached {
            Some(found) if !found.missing => found.output,
            other => {
                if let Some(found) = other {
                    previous = found.previous;
                    drop(found.output);
                }
                let role_request = r
                    .roles
                    .map(|request| {
                        let mut request = request.clone();
                        // 原请求可能含重复项；与已验证持久目录合并前用相同规范集合。
                        request.recipes = expected.clone();
                        request.retained_source_bytes = request
                            .retained_source_bytes
                            .checked_add(resident)
                            .expect("上方联合retained已检查");
                        for (recipe, _) in &previous {
                            if !request.recipes.contains(recipe) {
                                if request.recipes.len() == MAX_TEXTURE_ROLES_PER_SOURCE {
                                    return Err(XorError::message("同源规范角色联合目录超过64项"));
                                }
                                request.recipes.push(*recipe);
                            }
                        }
                        Ok(request)
                    })
                    .transpose()?;
                if let Some(cache) = &mut guard {
                    cache.note_producer();
                }
                let output = self.produce_cook(cook_produce::ProduceRequest {
                    importer,
                    path: r.path,
                    options,
                    root: &root,
                    before,
                    roles: role_request.as_ref(),
                    source_limit: r.max_source_bytes,
                    retained: resident,
                })?;
                for (recipe, digest) in &previous {
                    if output
                        .roles
                        .iter()
                        .find(|v| v.recipe == *recipe)
                        .is_none_or(|v| artifact_cache::output_digest(&v.data) != *digest)
                    {
                        return Err(XorError::message(
                            "同源用途扩充改变了既有实际产物，请严格重导入",
                        ));
                    }
                }
                output
            }
        };
        let ArtifactOutput { primary, mut roles } = output;
        let imported = self.publish_cook(cook_publish::CookPublication {
            asset_id: r.asset_id,
            path: r.path,
            options,
            profile: r.profile,
            source_hash: before.1,
            output: primary,
            started,
        })?;
        if let (Some(cache), Some((key, main))) = (&mut guard, key) {
            let proof = imported.source_proof.as_ref().unwrap_or(&main);
            // 原receipt发布后再次source验证；cache写失败不把成功业务撤销。
            if save_cache
                && verify_imported_source_proof(&root, r.path, proof, r.max_source_bytes).is_ok()
            {
                cache.save(WriteRequest {
                    key: &key,
                    proof,
                    imported: &imported,
                    roles: &roles,
                    options,
                    profile: r.profile,
                    role_output: r.roles.is_some(),
                    limits,
                });
            }
        }
        roles.retain(|v| expected.contains(&v.recipe));
        Ok(TextureRoleCookResult { imported, roles })
    }
}
