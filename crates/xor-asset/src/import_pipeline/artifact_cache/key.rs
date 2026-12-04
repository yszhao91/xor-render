//! 独立lookup身份不修改原Cook receipt：规范语义、主源、producer和项目相对身份。
use super::*;
pub(in crate::import_pipeline) fn artifact_key(
    producer: [u8; 32],
    proof: &ImportedSourceProof,
    profile: &str,
    options: &ImportOptions,
    role_output: bool,
) -> String {
    let mut h = Sha256::new();
    h.update(b"XOR-COOK-ARTIFACT/1\0");
    h.update(producer);
    h.update([u8::from(role_output)]); // 普通None与role Some发布flavor不能互相冒充。
    feed(&mut h, proof.main.project_path.as_bytes());
    h.update(proof.main.bytes.to_le_bytes());
    h.update(proof.main.sha256);
    feed(&mut h, profile.as_bytes());
    h.update([options.compression_quality.unwrap_or(80)]);
    let mut values = options.metadata.iter().collect::<Vec<_>>();
    values.sort_by(|a, b| a.0.cmp(b.0));
    for (k, v) in values {
        feed(&mut h, k.as_bytes());
        feed(&mut h, v.as_bytes());
    }
    format!("{:x}", h.finalize())
}
fn feed(h: &mut Sha256, bytes: &[u8]) {
    h.update((bytes.len() as u64).to_le_bytes());
    h.update(bytes);
}
