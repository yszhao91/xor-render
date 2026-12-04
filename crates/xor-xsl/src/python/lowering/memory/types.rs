//! 单一地址空间与权限合同；普通值的Ty和真实lvalue资格分别保存。
use super::super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::python::lowering) enum Space {
    Function,
    Private,
    Workgroup,
    Storage,
    Uniform,
}
impl Space {
    pub(in crate::python::lowering) fn name(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Private => "private",
            Self::Workgroup => "workgroup",
            Self::Storage => "storage",
            Self::Uniform => "uniform",
        }
    }
    pub(in crate::python::lowering) fn parse(v: &str) -> Option<Self> {
        Some(match v {
            "function" => Self::Function,
            "private" => Self::Private,
            "workgroup" => Self::Workgroup,
            "storage" => Self::Storage,
            "uniform" => Self::Uniform,
            _ => return None,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::python::lowering) enum Access {
    Read,
    ReadWrite,
}
impl Access {
    pub(in crate::python::lowering) fn name(self) -> &'static str {
        if self == Self::Read {
            "read"
        } else {
            "read_write"
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::python::lowering) struct Reference {
    pub space: Space,
    pub access: Access,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::python::lowering) struct PointerType {
    pub target: Box<Ty>,
    pub reference: Reference,
}
impl PointerType {
    pub(in crate::python::lowering) fn wgsl(&self) -> String {
        let suffix = if self.reference.space == Space::Storage {
            format!(",{}", self.reference.access.name())
        } else {
            String::new()
        };
        format!(
            "ptr<{},{}{suffix}>",
            self.reference.space.name(),
            self.target.wgsl()
        )
    }
}
#[derive(Clone)]
pub(in crate::python::lowering) struct Place {
    pub value: Value,
    pub reference: Reference,
}
