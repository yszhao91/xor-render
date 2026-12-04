//! 实际作者程序的冷摘要目录；共享程序只借原Arc，不把全局序号写进GPU。
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::Arc;
use xor_asset::CompiledMaterialProgram;

pub(in crate::canvas_wgpu) struct AuthorProgramDirectory {
    programs: Vec<Arc<CompiledMaterialProgram>>,
    digest: [u8; 32],
    capacity_bytes: u64,
}

impl AuthorProgramDirectory {
    /// 冷输入必须提供有限条目上界；相同摘要必须对应相同验证程序。
    pub(in crate::canvas_wgpu) fn from_programs(
        programs: impl IntoIterator<Item = Arc<CompiledMaterialProgram>>,
    ) -> Result<Arc<Self>, CanvasRenderError> {
        let programs = programs.into_iter();
        let upper = programs
            .size_hint()
            .1
            .ok_or_else(|| error("作者程序目录缺少有限输入上界"))?;
        upper
            .checked_mul(std::mem::size_of::<Arc<CompiledMaterialProgram>>())
            .ok_or_else(|| error("作者程序目录容量溢出"))?;
        let mut unique = Vec::<Arc<CompiledMaterialProgram>>::new();
        unique
            .try_reserve_exact(upper)
            .map_err(|_| error("作者程序目录无法分配"))?;
        if unique.capacity() > upper {
            return Err(error("作者程序目录分配超过输入容量上界"));
        }
        for program in programs {
            if unique.len() == upper {
                return Err(error("作者程序目录输入超过已预留上界"));
            }
            if program
                .as_wgsl()
                .is_some_and(|p| !p.reflection().resources.is_empty())
            {
                return Err(error("作者资源尚未接物理绑定合同"));
            }
            unique.push(program);
        }
        unique.sort_unstable_by_key(|p| p.digest());
        for pair in unique.windows(2) {
            if pair[0].digest() == pair[1].digest() && pair[0].as_ref() != pair[1].as_ref() {
                return Err(error("相同程序摘要不能代表不同已验证程序"));
            }
        }
        unique.dedup_by(|a, b| a.digest() == b.digest());
        // Vec保留真实已分配容量；不为收缩再同时分配一份目录。
        let capacity_bytes = unique
            .capacity()
            .checked_mul(std::mem::size_of::<Arc<CompiledMaterialProgram>>())
            .and_then(|n| n.checked_add(std::mem::size_of::<Self>()))
            .and_then(|n| n.checked_add(2 * std::mem::size_of::<usize>()))
            .and_then(|n| u64::try_from(n).ok())
            .ok_or_else(|| error("作者程序目录容量溢出"))?;
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(b"xor-author-program-directory-v2\0");
        hash.update(
            u64::try_from(unique.len())
                .map_err(|_| error("作者程序目录长度溢出"))?
                .to_le_bytes(),
        );
        for program in &unique {
            hash.update(program.digest());
        }
        Ok(Arc::new(Self {
            programs: unique,
            digest: hash.finalize().into(),
            capacity_bytes,
        }))
    }

    /// 冷集合身份只用于目录核对，单程序PSO身份取实际程序digest。
    pub(in crate::canvas_wgpu) fn digest(&self) -> [u8; 32] {
        self.digest
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn programs(&self) -> &[Arc<CompiledMaterialProgram>] {
        &self.programs
    }
    pub(in crate::canvas_wgpu) fn is_empty(&self) -> bool {
        self.programs.is_empty()
    }
    /// 返回目录持有的原Arc借用，不复制程序或再建映射。
    pub(in crate::canvas_wgpu) fn get(
        &self,
        digest: &[u8; 32],
    ) -> Option<&Arc<CompiledMaterialProgram>> {
        self.programs
            .binary_search_by_key(digest, |p| p.digest())
            .ok()
            .map(|i| &self.programs[i])
    }
    /// Vec实际容量、目录结构及Arc计数头的逻辑字节；不重复计共享程序载荷。
    pub(in crate::canvas_wgpu) fn capacity_bytes(&self) -> u64 {
        self.capacity_bytes
    }
}

pub(super) fn error(reason: &str) -> CanvasRenderError {
    CanvasRenderError::ProgramPreparationFailed {
        stage: "author material graph",
        reason: reason.into(),
    }
}
