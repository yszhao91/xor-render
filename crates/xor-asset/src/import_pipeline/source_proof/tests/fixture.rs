//! 同捕获字节的可控导入器，用于证明核验/发布事务风险。
use crate::import_pipeline::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use xor_base::{XorError, XorResult};

#[derive(Clone, Copy)]
pub(super) enum Behavior {
    Stable,
    MainBeforeCapture,
    MainAfterCapture,
    ExternalAfterCapture,
    NoProof,
}
pub(super) struct SourceImporter(pub Behavior);
impl AssetImporter for SourceImporter {
    fn extensions(&self) -> &[&str] {
        &["proof"]
    }
    fn requires_source_proof(&self) -> bool {
        true
    }
    fn import(&self, path: &Path, _: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        Ok((fs::read(path).map_err(io_error)?, Vec::new()))
    }
    fn import_with_source_proof(
        &self,
        path: &Path,
        _: &ImportOptions,
        root: Option<&Path>,
    ) -> XorResult<ImportedSourceOutput> {
        let root = root.ok_or_else(|| XorError::message("测试必须有实际项目root"))?;
        if matches!(self.0, Behavior::MainBeforeCapture) {
            fs::write(path, b"swap").map_err(io_error)?
        }
        let main = fs::read(path).map_err(io_error)?;
        let external_path = path.parent().unwrap().join("../shared.bin");
        let external = fs::read(&external_path).map_err(io_error)?;
        let proof = ImportedSourceProof {
            main: ImportedSourceDependency::from_bytes(root, path, &main)?,
            external: vec![ImportedSourceDependency::from_bytes(
                root,
                &external_path,
                &external,
            )?],
        };
        match self.0 {
            Behavior::MainAfterCapture => fs::write(path, b"swap").map_err(io_error)?,
            Behavior::ExternalAfterCapture => {
                fs::write(&external_path, b"modified").map_err(io_error)?
            }
            _ => {}
        }
        let mut data = main;
        data.extend_from_slice(&external);
        Ok(ImportedSourceOutput {
            data,
            dependencies: vec![AssetId::from_u64(301)],
            source_proof: (!matches!(self.0, Behavior::NoProof)).then_some(proof),
        })
    }
}
fn io_error(e: std::io::Error) -> XorError {
    XorError::message(e.to_string())
}
pub(super) struct Fixture {
    pub root: tempfile::TempDir,
    pub main: PathBuf,
    pub id: AssetId,
}
impl Fixture {
    pub fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("models")).unwrap();
        let main = root.path().join("models/source.proof");
        fs::write(&main, b"main").unwrap();
        fs::write(root.path().join("shared.bin"), b"external").unwrap();
        Self {
            root,
            main,
            id: AssetId::from_u64(41),
        }
    }
    pub fn pipeline(&self, behavior: Behavior) -> ImportPipeline {
        let mut pipeline = ImportPipeline::new()
            .with_metadata_root(self.root.path())
            .unwrap();
        pipeline.register_importer(Arc::new(SourceImporter(behavior)));
        pipeline
    }
    pub fn cook(&self, pipeline: &ImportPipeline) -> XorResult<ImportResult> {
        pipeline.cook_as(
            self.id,
            &self.main,
            &ImportOptions::default(),
            "source-test/1",
            4096,
        )
    }
    pub fn metadata(&self) -> PathBuf {
        self.root.path().join(".xor/import-metadata.json")
    }
}
