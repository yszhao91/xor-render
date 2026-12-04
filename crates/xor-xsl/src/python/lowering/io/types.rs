//! 属性只是已校验WGSL语义元数据，不接收任意作者源码片段。
use super::super::Ty;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::python::lowering) enum EntryStage {
    Compute,
    Vertex,
    Fragment,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::python::lowering) enum IOBinding {
    Builtin(String),
    Location(u32),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::python::lowering) struct IOAttributes {
    pub binding: Option<IOBinding>,
    pub interpolation: Option<(String, Option<String>)>,
    pub invariant: bool,
    pub blend_src: Option<u32>,
    pub align: Option<u32>,
    pub size: Option<u32>,
}
impl IOAttributes {
    pub(in crate::python::lowering) fn wgsl(&self) -> String {
        let mut a = Vec::new();
        if let Some(binding) = &self.binding {
            a.push(match binding {
                IOBinding::Builtin(n) => format!("@builtin({n})"),
                IOBinding::Location(n) => format!("@location({n})"),
            });
        }
        if let Some((kind, sampling)) = &self.interpolation {
            a.push(format!(
                "@interpolate({kind}{})",
                sampling.as_ref().map_or(String::new(), |s| format!(",{s}"))
            ));
        }
        if self.invariant {
            a.push("@invariant".into());
        }
        if let Some(n) = self.blend_src {
            a.push(format!("@blend_src({n})"));
        }
        if let Some(n) = self.align {
            a.push(format!("@align({n})"));
        }
        if let Some(n) = self.size {
            a.push(format!("@size({n})"));
        }
        if a.is_empty() {
            String::new()
        } else {
            format!("{} ", a.join(" "))
        }
    }
}
#[derive(Clone)]
pub(in crate::python::lowering) struct IoType {
    pub ty: Ty,
    pub attributes: IOAttributes,
}
