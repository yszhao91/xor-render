//! 先准入联合wire/typed费用，再借用验证全部实际来源/产物；损坏只miss重算。
use super::*;
pub(in crate::import_pipeline) struct ReadRequest<'a> {
    pub key: &'a str,
    pub importer: &'a dyn AssetImporter,
    pub root: &'a Path,
    pub path: &'a Path,
    pub options: &'a ImportOptions,
    pub role_output: bool,
    pub profile: &'a str,
    pub source_limit: u64,
    pub before: (u64, [u8; 32]),
    pub recipes: &'a [crate::TextureMipRecipe],
    pub author_receipt: Option<&'a str>,
    pub limits: CookArtifactReadLimits,
}
impl CookArtifactCache {
    pub(in crate::import_pipeline) fn lookup(
        &mut self,
        request: ReadRequest<'_>,
    ) -> Option<CachedArtifact> {
        if self.lock.is_none()
            || self.limits.max_disk_bytes == 0
            || self.limits.max_records == 0
            || self.limits.max_index_bytes == 0
        {
            return None;
        }
        let Some(entry) = self.entries.get(request.key).cloned() else {
            self.stats.misses += 1;
            return None;
        };
        match self.read_entry(&entry, &request) {
            Ok(found) => {
                self.clock = self.clock.saturating_add(1);
                if let Some(row) = self.entries.get_mut(request.key) {
                    row.touched = self.clock;
                }
                if found.missing {
                    self.stats.misses += 1;
                } else {
                    self.stats.hits += 1;
                }
                Some(found)
            }
            Err(e) => {
                self.stats.misses += 1;
                self.stats.last_error = Some(e.to_string());
                None
            }
        }
    }
    fn read_entry(&self, entry: &Entry, r: &ReadRequest<'_>) -> XorResult<CachedArtifact> {
        let wires = entry.blobs.iter().try_fold(0u64, |n, b| {
            n.checked_add(b.bytes).ok_or_else(|| fail("wire容量溢出"))
        })?;
        if !r.limits.admits(wires, entry.manifest.bytes) {
            return Err(fail("缓存全部wire/typed联合额度不足"));
        }
        let file = self
            .root
            .join("records")
            .join(format!("{}-{}.json", entry.key, entry.manifest.digest));
        let raw = filesystem::read(&file, entry.manifest.bytes)?;
        if raw.len() as u64 != entry.manifest.bytes || digest(&raw) != entry.manifest.digest {
            return Err(fail("manifest摘要不符"));
        }
        let value: serde_json::Value = serde_json::from_slice(&raw).map_err(fail)?;
        if value["roles"]
            .as_array()
            .is_none_or(|a| a.len() > super::super::MAX_TEXTURE_ROLES_PER_SOURCE)
            || value["dependencies"]
                .as_array()
                .is_none_or(|a| a.len() > 65_536)
            || value["proof"]["external"]
                .as_array()
                .is_none_or(|a| a.len() >= 65_536)
        {
            return Err(fail("manifest目录超额"));
        }
        let record: Record = serde_json::from_value(value).map_err(fail)?;
        if record.version != 1
            || record.key != entry.key
            || r.author_receipt != Some(record.receipt.as_str())
            || record.role_output != r.role_output
            || (!record.role_output && !record.roles.is_empty())
            || record.output_proof.is_some()
                != (r.role_output || r.importer.requires_source_proof())
            || r.before != (record.proof.main.bytes, record.proof.main.sha256)
            || record
                .output_proof
                .as_ref()
                .is_some_and(|p| p != &record.proof)
            || (r.importer.requires_source_proof() && record.output_proof.is_none())
        {
            return Err(fail("产物来源/版本不符"));
        }
        verify_imported_source_proof(r.root, r.path, &record.proof, r.source_limit)?;
        let actual = std::iter::once(&record.primary)
            .chain(record.roles.iter().map(|v| &v.blob))
            .collect::<Vec<_>>();
        if actual.len() != entry.blobs.len()
            || actual
                .iter()
                .zip(&entry.blobs)
                .any(|(a, b)| a.digest != b.digest || a.bytes != b.bytes)
        {
            return Err(fail("manifest与index的blob目录不同"));
        }
        let data = self.read_blob(&record.primary)?;
        r.importer.validate_cook_artifact_in_project(
            &data,
            &record.dependencies,
            r.root,
            &record.proof,
        )?;
        let receipt = super::super::fingerprint::receipt_with_proof(
            r.before.1,
            r.profile,
            r.options,
            &data,
            record.output_proof.as_ref(),
        );
        if receipt != record.receipt {
            return Err(fail("产物原Cook receipt不符"));
        }
        let mut roles = Vec::new();
        let mut previous = Vec::new();
        for row in record.roles {
            let recipe = crate::texture_role_recipe_from_suffix(&format!("role:{}", row.recipe))?;
            if previous.iter().any(|(old, _)| *old == recipe) {
                return Err(fail("用途重复"));
            }
            let bytes = self.read_blob(&row.blob)?;
            super::super::role_cook::validate_role(recipe, &bytes)?;
            previous.push((recipe, row.blob.digest));
            roles.push(crate::ImportedTextureRole {
                recipe,
                data: bytes,
            });
        }
        verify_imported_source_proof(r.root, r.path, &record.proof, r.source_limit)?;
        let missing = r
            .recipes
            .iter()
            .any(|recipe| !roles.iter().any(|v| v.recipe == *recipe));
        if !missing {
            roles.retain(|v| r.recipes.contains(&v.recipe));
        }
        Ok(CachedArtifact {
            output: ArtifactOutput {
                primary: ImportedSourceOutput {
                    data,
                    dependencies: record.dependencies,
                    source_proof: record.output_proof,
                },
                roles,
            },
            missing,
            previous,
        })
    }
    fn read_blob(&self, blob: &Blob) -> XorResult<Vec<u8>> {
        if !hash_name(&blob.digest) || blob.bytes > 1 << 30 {
            return Err(fail("blob描述无效"));
        }
        let bytes = filesystem::read(
            &self.root.join("blobs").join(format!("{}.bin", blob.digest)),
            blob.bytes,
        )?;
        if bytes.len() as u64 != blob.bytes || digest(&bytes) != blob.digest {
            return Err(fail("blob长度或SHA不符"));
        }
        Ok(bytes)
    }
}
