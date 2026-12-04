//! 控制token只在真实重汇合点去除；SSA值与可写局部存储分开。
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Token = (u32, usize);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct State {
    pub memory: BTreeMap<Root, Value>,
    pub values: Vec<Option<Value>>,
    pub control: BTreeSet<Token>,
}

impl State {
    pub fn empty() -> Self {
        Self {
            memory: BTreeMap::new(),
            values: Vec::new(),
            control: BTreeSet::new(),
        }
    }
    pub fn join(&self, other: &Self) -> Self {
        let mut result = self.clone();
        result.merge_from(other);
        result
    }
    // 唯一依赖格合并核；拥有target时原地合并，需保留两输入时由join先克隆。
    fn merge_from(&mut self, other: &Self) {
        self.control.extend(other.control.iter().copied());
        for (root, value) in &other.memory {
            self.memory
                .entry(root.clone())
                .and_modify(|old| *old = old.join(value))
                .or_insert_with(|| value.clone());
        }
        self.values
            .resize(self.values.len().max(other.values.len()), None);
        for (i, value) in other.values.iter().enumerate() {
            if let Some(value) = value {
                self.values[i] = Some(
                    self.values[i]
                        .as_ref()
                        .map_or_else(|| value.clone(), |old| old.join(value)),
                );
            }
        }
    }
    pub fn load(&self, place: &Place) -> Value {
        let mut result = self
            .memory
            .get(&place.root)
            .cloned()
            .unwrap_or_else(|| Value::scalar(true));
        for index in &place.path {
            result = result.member(*index);
        }
        result
    }
    pub fn merge(target: &mut Option<Self>, next: Option<Self>) {
        if let Some(next) = next {
            match target {
                Some(old) => old.merge_from(&next),
                // 没有另一条路径时直接转交所有权；真实两路径仍走同一依赖格核。
                None => *target = Some(next),
            }
        }
    }
}

pub(super) struct Frame<'a> {
    pub id: u32,
    pub function: &'a Function,
    pub arguments: Vec<Value>,
}

#[derive(Default)]
pub(super) struct Flow {
    pub normal: Option<State>,
    pub breaks: Option<State>,
    pub continues: Option<State>,
    pub returned: Option<(State, Value)>,
    pub killed: bool,
}

impl Flow {
    pub fn normal(state: State) -> Self {
        Self {
            normal: Some(state),
            ..Self::default()
        }
    }
    pub fn abrupt(&self) -> bool {
        self.breaks.is_some() || self.continues.is_some() || self.returned.is_some() || self.killed
    }
    pub fn exits(&mut self, next: Self) {
        State::merge(&mut self.breaks, next.breaks);
        State::merge(&mut self.continues, next.continues);
        if let Some((state, value)) = next.returned {
            self.returned = Some(match self.returned.take() {
                Some((a, v)) => (a.join(&state), v.join(&value)),
                // 首条返回路径无需合流；直接接管State和值，避免map_or急切深拷贝。
                None => (state, value),
            });
        }
        self.killed |= next.killed;
    }
}
