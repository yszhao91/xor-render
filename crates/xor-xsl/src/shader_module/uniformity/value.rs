//! 有限依赖格：局部值保留字段信息，指针保留真实调用帧与成员路径。
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Root {
    Local(u32, usize),
    Global(naga::Handle<naga::GlobalVariable>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub root: Root,
    pub path: Vec<Option<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Value {
    /// 未单独记录成员的默认依赖；已覆盖的字段可以有更精确的信息。
    pub varying: bool,
    pub fields: BTreeMap<u32, Value>,
    pub pointer: Option<Place>,
}

impl Value {
    pub fn scalar(varying: bool) -> Self {
        Self {
            varying,
            fields: BTreeMap::new(),
            pointer: None,
        }
    }
    pub fn pointer(root: Root) -> Self {
        Self {
            pointer: Some(Place {
                root,
                path: Vec::new(),
            }),
            ..Self::scalar(false)
        }
    }
    pub fn any(&self) -> bool {
        self.varying || self.fields.values().any(Self::any)
    }
    /// 整体受控制依赖时，已展开字段也必须传播，不能只修改未记录字段的默认值。
    pub fn taint(&mut self, varying: bool) {
        if varying {
            self.varying = true;
            for field in self.fields.values_mut() {
                field.taint(true);
            }
        }
    }
    pub fn member(&self, index: Option<u32>) -> Self {
        if let Some(place) = &self.pointer {
            let mut result = self.clone();
            result.pointer.as_mut().unwrap().path.push(index);
            debug_assert_eq!(result.pointer.as_ref().unwrap().root, place.root);
            return result;
        }
        index
            .and_then(|i| self.fields.get(&i))
            .cloned()
            .unwrap_or_else(|| {
                Self::scalar(if index.is_some() {
                    self.varying
                } else {
                    self.any()
                })
            })
    }
    pub fn join(&self, other: &Self) -> Self {
        let mut result = Self::scalar(self.varying || other.varying);
        if self.pointer == other.pointer {
            result.pointer = self.pointer.clone();
        }
        for key in self.fields.keys().chain(other.fields.keys()) {
            result.fields.insert(
                *key,
                self.member(Some(*key)).join(&other.member(Some(*key))),
            );
        }
        result
    }
    pub fn store(&mut self, path: &[Option<u32>], value: Value) {
        let Some((&index, tail)) = path.split_first() else {
            *self = value;
            return;
        };
        if let Some(index) = index {
            let inherited = Self::scalar(self.varying);
            self.fields
                .entry(index)
                .or_insert(inherited)
                .store(tail, value);
        } else {
            // 动态索引可能写任一成员；只扩大依赖，不能偷偷认定写入某个常量槽。
            self.taint(value.any());
        }
    }
}
