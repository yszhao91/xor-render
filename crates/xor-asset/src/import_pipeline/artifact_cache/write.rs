//! 成功Cook后先完整不可变blob/manifest，最后index发布；缓存故障不倒退业务成功。
use super::*;
pub(in crate::import_pipeline) struct WriteRequest<'a> {
    pub key: &'a str,
    pub proof: &'a ImportedSourceProof,
    pub imported: &'a ImportResult,
    pub roles: &'a [crate::ImportedTextureRole],
    pub options: &'a ImportOptions,
    pub role_output: bool,
    pub profile: &'a str,
    pub limits: CookArtifactReadLimits,
}
impl CookArtifactCache {
    pub(in crate::import_pipeline) fn save(&mut self, r: WriteRequest<'_>) {
        if self.lock.is_none()
            || self.limits.max_disk_bytes == 0
            || self.limits.max_records == 0
            || self.limits.max_index_bytes == 0
        {
            return;
        }
        if let Err(e) = self.save_inner(r) {
            self.stats.index_resident_bytes = self.directory_bytes().unwrap_or(0);
            let _ = self.observe_disk();
            self.stats.last_error = Some(e.to_string());
        }
    }
    fn save_inner(&mut self, r: WriteRequest<'_>) -> XorResult<()> {
        if r.roles.len() > super::super::MAX_TEXTURE_ROLES_PER_SOURCE {
            return Err(fail("同源规范角色目录超过64项"));
        }
        let describe = |data: &[u8]| Blob {
            digest: digest(data),
            bytes: data.len() as u64,
        };
        let primary = describe(&r.imported.data);
        let roles = r
            .roles
            .iter()
            .map(|v| Role {
                recipe: v.recipe.metadata_value().expect("用途已验证"),
                blob: describe(&v.data),
            })
            .collect::<Vec<_>>();
        let receipt = super::super::fingerprint::receipt_with_proof(
            r.proof.main.sha256,
            r.profile,
            r.options,
            &r.imported.data,
            r.imported.source_proof.as_ref(),
        );
        let record = RecordWrite {
            version: 1,
            key: r.key,
            receipt: &receipt,
            role_output: r.role_output,
            proof: r.proof,
            output_proof: r.imported.source_proof.as_ref(),
            dependencies: &r.imported.dependencies,
            primary,
            roles,
        };
        let blobs = std::iter::once(record.primary.clone())
            .chain(record.roles.iter().map(|v| v.blob.clone()))
            .collect::<Vec<_>>();
        let wires = blobs.iter().try_fold(0u64, |n, b| {
            n.checked_add(b.bytes).ok_or_else(|| fail("wire溢出"))
        })?;
        let length = manifest::encoded_len(&record, 16 << 20)?;
        if !r.limits.admits(wires, length) {
            return Err(fail("缓存小目录/编码临时容量不足"));
        }
        let bytes = manifest::encode(&record, length)?;
        let manifest = describe(&bytes);
        self.clock = self.clock.saturating_add(1);
        let entry = Entry {
            key: r.key.into(),
            manifest: manifest.clone(),
            blobs,
            touched: self.clock,
        };
        self.make_room(&entry)?;
        // 原成功record必须保留到新index完整发布；先用shadow目录计算磁盘准入。
        let old = self.entries.insert(r.key.into(), entry);
        let fit = self.entries.len() <= self.limits.max_records as usize
            && self
                .physical_bytes()
                .is_ok_and(|n| n <= self.limits.max_disk_bytes);
        if !fit {
            self.entries.remove(r.key);
            if let Some(old) = old {
                self.entries.insert(r.key.into(), old);
            }
            return Err(fail("当前缓存容量不足；须冷回收后再写"));
        }
        let result = (|| {
            for data in std::iter::once(r.imported.data.as_slice())
                .chain(r.roles.iter().map(|v| v.data.as_slice()))
            {
                let path = self
                    .root
                    .join("blobs")
                    .join(format!("{}.bin", digest(data)));
                // 同摘要文件也重新验证，损坏blob由本次真实producer安全替换。
                let valid = filesystem::check_path(&path).is_ok()
                    && super::super::fingerprint::source_info(&path, data.len() as u64).is_ok_and(
                        |(len, hash)| {
                            len == data.len() as u64
                                && hash.as_slice() == Sha256::digest(data).as_slice()
                        },
                    );
                if !valid {
                    filesystem::replace(&path, data)?;
                }
            }
            filesystem::replace(
                &self
                    .root
                    .join("records")
                    .join(format!("{}-{}.json", r.key, manifest.digest)),
                &bytes,
            )?;
            self.persist()
        })();
        if let Err(e) = result {
            self.entries.remove(r.key);
            if let Some(old) = old {
                self.entries.insert(r.key.into(), old);
            }
            return Err(e);
        }
        self.stats.writes += 1;
        self.sweep()?;
        Ok(())
    }
}
