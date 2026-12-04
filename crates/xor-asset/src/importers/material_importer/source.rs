//! 唯一XMT捕获和程序派生；程序按项目根相对路径读取并加入原同源证明。
use super::*;
use crate::{
    AssetIdentityStore, ImportedSourceDependency, ImportedSourceProof, MaterialGraphOverride,
    MaterialProgramSource,
};

// 冷捕获与暖缓存重验共用源容量/解析工作预算；不把小Cook wire当作小作者源。
pub(super) const MAX_SOURCE_BYTES: u64 = 16 << 20;
pub(super) const SOURCE_PARSE_FACTOR: u64 = 32;

fn source_capacity(retained: u64) -> XorResult<u64> {
    (1_u64 << 30)
        .checked_sub(retained)
        .map(|bytes| bytes / SOURCE_PARSE_FACTOR)
        .ok_or_else(|| XorError::message("材质源/解析/cache目录联合容量超额"))
}

pub(super) fn capture(
    path: &Path,
    project_root: Option<&Path>,
    identities: Option<&AssetIdentityStore>,
    retained: u64,
) -> XorResult<(MaterialPayload, ImportedSourceProof)> {
    if !path.extension().is_some_and(|ext| {
        MaterialImporter::new()
            .extensions()
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    }) {
        return Err(XorError::message(
            "只有.xmt及其读取别名可导入为材质；着色代码需由.xmt引用",
        ));
    }
    let absolute = path
        .canonicalize()
        .map_err(|e| XorError::message(e.to_string()))?;
    let fallback = absolute
        .parent()
        .ok_or_else(|| XorError::message("材质源没有父目录"))?;
    let root = project_root.unwrap_or(fallback);
    let capacity = source_capacity(retained)?;
    let (source, main) =
        ImportedSourceDependency::capture_utf8(root, path, capacity.min(MAX_SOURCE_BYTES))?;
    let (material, program_proof) = decode(&source, root, identities, retained)?;
    let mut external = Vec::new();
    if let Some(proof) = program_proof {
        external.push(proof);
    }
    Ok((material, ImportedSourceProof { main, external }))
}

pub(super) fn decode(
    source: &str,
    root: &Path,
    identities: Option<&AssetIdentityStore>,
    retained: u64,
) -> XorResult<(MaterialPayload, Option<ImportedSourceDependency>)> {
    let capacity = source_capacity(retained)?;
    let main_bytes = source.len() as u64;
    if main_bytes > capacity.min(MAX_SOURCE_BYTES) {
        return Err(XorError::message("材质源超过联合读取额度"));
    }
    let mut material = MaterialPayload::from_source_with_identities(source, identities)?;
    let mut external = None;
    if let Some(program_source) = &material.program {
        let path = program_source.path();
        let budget = (capacity - main_bytes).min(xor_xsl::MAX_SOURCE_BYTES as u64);
        let (source, proof) =
            ImportedSourceDependency::capture_utf8(root, &root.join(path), budget)?;
        match program_source {
            MaterialProgramSource::Xsl { .. } => {
                let program = xor_xsl::compile_xsl(&source, &proof.project_path)
                    .map_err(|e| XorError::message(e.to_string()))?;
                material.artifact = Some(program.artifact().into());
            }
            MaterialProgramSource::Module {
                vertex_entry,
                fragment_entry,
                target_naga_bits,
                ..
            } => {
                let working = crate::PostProcessMaterialProgram::compile_working_bytes();
                let sources = main_bytes
                    .checked_add(proof.bytes)
                    .and_then(|n| n.checked_mul(SOURCE_PARSE_FACTOR));
                if sources
                    .and_then(|n| n.checked_add(working))
                    .and_then(|n| n.checked_add(retained))
                    .is_none_or(|n| n > 1 << 30)
                {
                    return Err(XorError::message("XMT/Module解析/cache联合工作容量超额"));
                }
                let artifact = crate::PostProcessMaterialArtifact::capture(
                    &source,
                    &proof.project_path,
                    vertex_entry,
                    fragment_entry,
                    *target_naga_bits,
                )?;
                material.artifact = Some(crate::MaterialCookArtifact::PostProcess { artifact });
            }
            MaterialProgramSource::Wgsl { interface, .. } => {
                // 原生作者没有产物ABI声明；由同次验证IR推导ABI4/5，不能先填ABI4误拒Mask。
                let compiled = xor_xsl::native_wgsl::compile(
                    &source,
                    &proof.project_path,
                    &xor_xsl::native_wgsl::NativeWgslOptions {
                        interface: interface.clone(),
                        ..Default::default()
                    },
                )
                .map_err(|error| XorError::message(error.to_string()))?;
                material.artifact = Some(
                    xor_xsl::CompiledMaterialProgram::Wgsl(compiled)
                        .artifact()
                        .into(),
                );
            }
        }
        external = Some(proof);
    }
    // 新合同统一持有程序；Disabled仍保留原显式覆盖，不能变成继承。
    match material.graph.take() {
        Some(MaterialGraphOverride::Graph(graph)) => {
            material.artifact = Some(xor_xsl::MaterialProgramArtifact::Graph { graph }.into());
        }
        other => material.graph = other,
    }
    material.validate_cooked_program()?;
    Ok((material, external))
}
