//! 只有同一编码帧实际使用的作者PSO强读者；不是编译缓存或程序银行。
use crate::canvas_wgpu::{
    compute::PreparedGraphicsProgram, scene::material_programs::AuthorProgramOwner,
};
use std::sync::Arc;
pub(super) enum RetainedAuthorProgram {
    Surface(Arc<AuthorProgramOwner>),
    Graphics(PreparedGraphicsProgram),
}
impl RetainedAuthorProgram {
    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Surface(a), Self::Surface(b)) => Arc::ptr_eq(a, b),
            (Self::Graphics(a), Self::Graphics(b)) => a.same_owner(b),
            _ => false,
        }
    }
}
