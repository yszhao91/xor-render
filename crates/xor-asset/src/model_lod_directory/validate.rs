use super::{
    ModelLodDirectoryError as Error, ModelLodDirectoryLimits, ModelLodLevel, ModelLodManifest,
};
use std::collections::HashSet;

pub(super) fn path_key(value: &str, max_bytes: usize) -> Result<String, Error> {
    if value.is_empty() || value.len() > max_bytes || value.contains(['\0', ':']) {
        return Err(Error::Path);
    }
    let key = value.replace('\\', "/");
    if key
        .split('/')
        .any(|part| part.is_empty() || matches!(part, "." | "..") || part.ends_with(['.', ' ']))
    {
        return Err(Error::Path);
    }
    Ok(key.to_ascii_lowercase())
}

impl ModelLodManifest {
    /// 仅验证作者目录的有限解析与引用合同；不自动证明作者声明的几何误差。
    pub fn validate(&self, limits: ModelLodDirectoryLimits) -> Result<(), Error> {
        if self.schema_version != 1 {
            return Err(Error::Schema);
        }
        if self.revision == 0
            || self.base.import_revision == 0
            || self.levels.iter().any(|level| level.import_revision == 0)
        {
            return Err(Error::Revision);
        }
        if self.levels.len() > limits.max_levels {
            return Err(Error::Capacity);
        }
        let mut paths = HashSet::new();
        paths.insert(path_key(&self.base.model_path, limits.max_path_bytes)?);
        let mut previous = 0.0;
        for level in &self.levels {
            if !paths.insert(path_key(&level.model_path, limits.max_path_bytes)?) {
                return Err(Error::DuplicateReference);
            }
            if !level.geometric_error_local.is_finite() || level.geometric_error_local < previous {
                return Err(Error::Metric);
            }
            previous = level.geometric_error_local;
        }
        Ok(())
    }

    /// 仅同一已知旁车比较作者修订；不冒称全项目历史墓碑已实现。
    pub fn validate_transition(&self, previous: &Self) -> Result<(), Error> {
        if self.revision < previous.revision {
            return Err(Error::RevisionRegression);
        }
        if self.revision == previous.revision && self != previous {
            return Err(Error::RevisionCollision);
        }
        Ok(())
    }
}
impl PartialEq for ModelLodLevel {
    fn eq(&self, right: &Self) -> bool {
        self.model_path
            .replace('\\', "/")
            .eq_ignore_ascii_case(&right.model_path.replace('\\', "/"))
            && self.import_revision == right.import_revision
            && self.geometric_error_local.to_bits() == right.geometric_error_local.to_bits()
    }
}
impl PartialEq for ModelLodManifest {
    fn eq(&self, right: &Self) -> bool {
        self.schema_version == right.schema_version
            && self.revision == right.revision
            && self.material_binding == right.material_binding
            && self
                .base
                .model_path
                .replace('\\', "/")
                .eq_ignore_ascii_case(&right.base.model_path.replace('\\', "/"))
            && self.base.import_revision == right.base.import_revision
            && self.levels == right.levels
    }
}
