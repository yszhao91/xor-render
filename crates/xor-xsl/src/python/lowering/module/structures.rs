//! 同一结构DAG核一次计算runtime/可复制资格，避免为atomic另抄树遍历。
use super::*;
#[derive(Clone, Copy)]
struct Capabilities {
    runtime: bool,
    copyable: bool,
}
impl Compiler<'_> {
    pub(super) fn check_structures(&mut self) -> Result<()> {
        fn child(
            ty: &Ty,
            all: &BTreeMap<String, &Structure>,
            path: &mut BTreeSet<String>,
            done: &mut BTreeMap<String, Capabilities>,
        ) -> Option<Capabilities> {
            match ty {
                Ty::Struct(n) => visit(n, all, path, done),
                Ty::RuntimeArray(t) | Ty::WorkgroupArray(t, _) => {
                    child(t, all, path, done).map(|_| Capabilities {
                        runtime: true,
                        copyable: false,
                    })
                }
                Ty::Array(t, _) => child(t, all, path, done),
                Ty::Atomic(_) | Ty::Pointer(_) | Ty::Resource(_) | Ty::Void | Ty::Symbol(_) => {
                    Some(Capabilities {
                        runtime: false,
                        copyable: false,
                    })
                }
                _ => Some(Capabilities {
                    runtime: false,
                    copyable: true,
                }),
            }
        }
        fn visit(
            name: &str,
            all: &BTreeMap<String, &Structure>,
            path: &mut BTreeSet<String>,
            done: &mut BTreeMap<String, Capabilities>,
        ) -> Option<Capabilities> {
            if let Some(value) = done.get(name) {
                return Some(*value);
            }
            if !path.insert(name.into()) {
                return None;
            }
            let result = all.get(name)?.fields.iter().try_fold(
                Capabilities {
                    runtime: false,
                    copyable: true,
                },
                |a, (_, ty)| {
                    child(ty, all, path, done).map(|b| Capabilities {
                        runtime: a.runtime || b.runtime,
                        copyable: a.copyable && b.copyable,
                    })
                },
            );
            path.remove(name);
            if let Some(value) = result {
                done.insert(name.into(), value);
            }
            result
        }
        let all = self
            .structures
            .values()
            .map(|s| (s.name.clone(), s))
            .collect();
        let mut done = BTreeMap::new();
        if self
            .structures
            .values()
            .any(|s| visit(&s.name, &all, &mut BTreeSet::new(), &mut done).is_none())
        {
            return Err(XslDiagnostic::at(
                self.source,
                self.filename,
                0,
                "结构含递归或未知字段类型",
            ));
        }
        for s in self.structures.values_mut() {
            let c = done[&s.name];
            s.runtime_array = c.runtime;
            s.copyable = c.copyable;
        }
        Ok(())
    }
    pub(in crate::python::lowering) fn runtime_type(&self, ty: &Ty) -> bool {
        match ty {
            Ty::RuntimeArray(_) | Ty::WorkgroupArray(..) => true,
            Ty::Array(t, _) => self.runtime_type(t),
            Ty::Struct(n) => self
                .structures
                .values()
                .find(|s| &s.name == n)
                .is_some_and(|s| s.runtime_array),
            _ => false,
        }
    }
    pub(in crate::python::lowering) fn copyable_type(&self, ty: &Ty) -> bool {
        match ty {
            Ty::RuntimeArray(_)
            | Ty::WorkgroupArray(..)
            | Ty::Atomic(_)
            | Ty::Pointer(_)
            | Ty::Resource(_)
            | Ty::Void
            | Ty::AbstractFloat
            | Ty::AbstractFloatVector(_)
            | Ty::Symbol(_) => false,
            Ty::Array(t, _) => self.copyable_type(t),
            Ty::Struct(n) => self
                .structures
                .values()
                .find(|s| &s.name == n)
                .is_some_and(|s| s.copyable),
            _ => true,
        }
    }
}
