//! Python作者只经同一typed WGSL/Naga通道；模块不执行Python或拥有GPU状态。
mod annotations;
mod assignment;
mod binary;
mod binding;
mod calls;
mod constructors;
mod control;
mod entries;
mod expression;
mod functions;
mod integer;
mod intrinsics;
mod io;
mod loops;
mod math;
mod memory;
mod module;
mod module_declarations;
mod parameter_defaults;
mod parameters;
mod predeclared;
mod resources;
mod state;
mod statements;
mod surface;
mod textures;
mod types;
use super::XslDiagnostic;
use crate::frontend::{GeneratedOrigin, LoweredModule, LoweredShader};
use io::{EntryStage, IOAttributes, IoType};
use memory::{Access, Place, PointerType, Reference, Space};
use predeclared::BuiltinResult;
use resources::ResourceTy;
use rustpython_parser::ast::{self, Ranged};
use state::*;
use std::collections::{BTreeMap, BTreeSet};
use types::*;
#[cfg(test)]
mod tests;

/// 只产生可验证着色模块与原始位置；共同后端负责Naga验证、链接与资源准入。
pub(super) fn lower(source: &str, filename: &str, suite: &[ast::Stmt]) -> Result<LoweredShader> {
    Compiler::new(source, filename).lower_module(suite)
}

/// 通用Module与Surface复用同一Compiler，只有声明根与隐式上下文合同不同。
pub(super) fn lower_executable(
    source: &str,
    filename: &str,
    suite: &[ast::Stmt],
) -> Result<LoweredModule> {
    let mut compiler = Compiler::new(source, filename);
    compiler.target = LoweringTarget::Module;
    compiler.lower_executable(suite)
}
