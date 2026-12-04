//! 阶段IO与普通值类型分离；同一属性合同用于入口、返回值与结构字段。
mod annotations;
mod types;
pub(super) use types::{EntryStage, IOAttributes, IoType};
