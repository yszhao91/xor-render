//! worker错误详情有界；错误类型/Limit数据保持，有限文本在worker整理后才进结果槽。
use super::{error::EnvironmentPreparationError, mailbox::WorkerOutcome};
use xor_asset::EnvironmentImportError;

const MAX_DETAIL_BYTES: usize = 512;
pub(super) fn bounded(outcome: WorkerOutcome) -> WorkerOutcome {
    let WorkerOutcome::Failed(EnvironmentPreparationError::Import(error)) = outcome else {
        return outcome;
    };
    let error = match error {
        EnvironmentImportError::Io(detail) => EnvironmentImportError::Io(detail_text(detail)),
        EnvironmentImportError::Decode(detail) => {
            EnvironmentImportError::Decode(detail_text(detail))
        }
        other => other,
    };
    WorkerOutcome::Failed(EnvironmentPreparationError::Import(error))
}
fn detail_text(detail: String) -> String {
    let mut end = detail.len().min(MAX_DETAIL_BYTES - 3);
    while !detail.is_char_boundary(end) {
        end -= 1;
    }
    let clipped = if detail.len() > MAX_DETAIL_BYTES {
        format!("{}...", &detail[..end])
    } else {
        detail
    };
    // Box转换固定拥有容量为实际长度；不能仅truncate却继续持大capacity。
    clipped.into_boxed_str().into_string()
}
