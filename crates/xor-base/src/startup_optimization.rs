/// 启动优化系统
///
/// 提供并行加载、预编译和启动分析功能
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// 启动阶段
#[derive(Debug, Clone)]
pub struct StartupPhase {
    pub name: String,
    pub start_time: f32,
    pub end_time: f32,
}

impl StartupPhase {
    pub fn new(name: String, start_time: f32) -> Self {
        Self {
            name,
            start_time,
            end_time: start_time,
        }
    }

    pub fn finish(&mut self, end_time: f32) {
        self.end_time = end_time;
    }

    pub fn duration(&self) -> f32 {
        self.end_time - self.start_time
    }
}

/// 启动分析器
pub struct StartupProfiler {
    phases: Vec<StartupPhase>,
    current_phase: Option<usize>,
    current_time: f32,
}

impl StartupProfiler {
    pub fn new() -> Self {
        Self {
            phases: Vec::new(),
            current_phase: None,
            current_time: 0.0,
        }
    }

    pub fn begin_phase(&mut self, name: String) {
        if let Some(idx) = self.current_phase {
            self.phases[idx].finish(self.current_time);
        }

        let phase = StartupPhase::new(name, self.current_time);
        self.phases.push(phase);
        self.current_phase = Some(self.phases.len() - 1);
    }

    pub fn end_phase(&mut self) {
        if let Some(idx) = self.current_phase {
            self.phases[idx].finish(self.current_time);
            self.current_phase = None;
        }
    }

    pub fn advance_time(&mut self, delta: f32) {
        self.current_time += delta;
    }

    pub fn total_time(&self) -> f32 {
        self.current_time
    }

    pub fn get_phase_duration(&self, name: &str) -> Option<f32> {
        self.phases
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.duration())
    }

    pub fn get_slowest_phase(&self) -> Option<&StartupPhase> {
        self.phases
            .iter()
            .max_by(|a, b| a.duration().partial_cmp(&b.duration()).unwrap())
    }

    pub fn phase_count(&self) -> usize {
        self.phases.len()
    }
}

impl Default for StartupProfiler {
    fn default() -> Self {
        Self::new()
    }
}

/// 延迟初始化器
pub struct LazyInitializer<T> {
    value: Option<Arc<T>>,
    initializer: Option<Box<dyn Fn() -> T>>,
}

impl<T> LazyInitializer<T> {
    pub fn new<F>(initializer: F) -> Self
    where
        F: Fn() -> T + 'static,
    {
        Self {
            value: None,
            initializer: Some(Box::new(initializer)),
        }
    }

    pub fn get(&mut self) -> Arc<T> {
        if self.value.is_none()
            && let Some(init) = self.initializer.take()
        {
            self.value = Some(Arc::new(init()));
        }
        self.value.as_ref().unwrap().clone()
    }

    pub fn is_initialized(&self) -> bool {
        self.value.is_some()
    }
}

/// 启动优先级管理器
pub struct StartupPriorityManager {
    priorities: HashMap<String, u32>,
    execution_order: VecDeque<String>,
}

impl StartupPriorityManager {
    pub fn new() -> Self {
        Self {
            priorities: HashMap::new(),
            execution_order: VecDeque::new(),
        }
    }

    pub fn set_priority(&mut self, name: String, priority: u32) {
        self.priorities.insert(name.clone(), priority);
        self.update_execution_order();
    }

    fn update_execution_order(&mut self) {
        let mut items: Vec<_> = self.priorities.iter().collect();
        items.sort_by_key(|&(_, &priority)| std::cmp::Reverse(priority));

        self.execution_order.clear();
        for (name, _) in items {
            self.execution_order.push_back(name.clone());
        }
    }

    pub fn get_next(&mut self) -> Option<String> {
        self.execution_order.pop_front()
    }

    pub fn get_priority(&self, name: &str) -> Option<u32> {
        self.priorities.get(name).copied()
    }

    pub fn remaining_count(&self) -> usize {
        self.execution_order.len()
    }
}

impl Default for StartupPriorityManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;

#[path = "startup_optimization/loading.rs"]
mod loading;
pub use loading::LoadTask;
pub use loading::ParallelLoader;
#[path = "startup_optimization/precompilation.rs"]
mod precompilation;
pub use precompilation::ResourcePrecompiler;
pub use precompilation::ResourceType;
