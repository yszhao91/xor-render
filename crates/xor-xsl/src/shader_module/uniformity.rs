//! 通用一致性分析唯一核；阶段输入和Surface导入由policy/入口适配，不复制CFG。
mod calls;
mod checker;
mod control;
mod diagnostics;
mod expressions;
mod loops;
mod module;
mod policy;
mod side_effects;
mod state;
mod value;

use checker::Checker;
pub(crate) use checker::{validate_entry, validate_function};
pub(crate) use module::validate_module;
use naga::{Expression, Function, Handle, Module, Span};
pub(crate) use policy::Policy;
use state::{Flow, Frame, State};
pub(crate) use value::Value;
use value::{Place, Root};
pub(crate) type Result<T> = std::result::Result<T, (Span, String)>;
