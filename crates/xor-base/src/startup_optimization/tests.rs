//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_load_task_creation() {
    let task = LoadTask::new(0, "test".to_string())
        .with_priority(10)
        .with_dependencies(vec![1, 2])
        .with_estimated_time(2.5);

    assert_eq!(task.id, 0);
    assert_eq!(task.name, "test");
    assert_eq!(task.priority, 10);
    assert_eq!(task.dependencies, vec![1, 2]);
    assert_eq!(task.estimated_time, 2.5);
}

#[test]
fn test_parallel_loader_creation() {
    let loader = ParallelLoader::new(4);
    assert_eq!(loader.max_parallel, 4);
    assert!(loader.is_complete());
}

#[test]
fn test_parallel_loader_add_task() {
    let mut loader = ParallelLoader::new(4);
    let task = LoadTask::new(0, "test".to_string());
    loader.add_task(task);
    assert!(!loader.is_complete());
}

#[test]
fn test_parallel_loader_update() {
    let mut loader = ParallelLoader::new(2);
    loader.add_task(LoadTask::new(0, "task1".to_string()));
    loader.add_task(LoadTask::new(1, "task2".to_string()));

    loader.update();
    assert_eq!(loader.in_progress.len(), 2);

    loader.update();
    assert!(loader.is_complete());
}

#[test]
fn test_parallel_loader_dependencies() {
    let mut loader = ParallelLoader::new(2);
    loader.add_task(LoadTask::new(0, "task1".to_string()));
    loader.add_task(LoadTask::new(1, "task2".to_string()).with_dependencies(vec![0]));

    loader.update();
    loader.update();
    loader.update();

    assert!(loader.is_complete());
}

#[test]
fn test_parallel_loader_progress() {
    let mut loader = ParallelLoader::new(2);
    loader.add_task(LoadTask::new(0, "task1".to_string()));
    loader.add_task(LoadTask::new(1, "task2".to_string()));

    assert_eq!(loader.progress(), 0.0);
    loader.update();
    loader.update();
    assert_eq!(loader.progress(), 1.0);
}

#[test]
fn test_resource_precompiler_creation() {
    let compiler = ResourcePrecompiler::new();
    assert_eq!(compiler.total_compiled(), 0);
}

#[test]
fn test_resource_precompiler_compile() {
    let mut compiler = ResourcePrecompiler::new();
    compiler.precompile(ResourceType::Shader, "test.shader".to_string());
    assert_eq!(compiler.compiled_count(ResourceType::Shader), 1);
}

#[test]
fn test_resource_precompiler_is_compiled() {
    let mut compiler = ResourcePrecompiler::new();
    compiler.precompile(ResourceType::Shader, "test.shader".to_string());
    assert!(compiler.is_compiled(ResourceType::Shader, "test.shader"));
    assert!(!compiler.is_compiled(ResourceType::Shader, "other.shader"));
}

#[test]
fn test_resource_precompiler_cache_hit_rate() {
    let mut compiler = ResourcePrecompiler::new();
    compiler.precompile(ResourceType::Shader, "test.shader".to_string());

    compiler.is_compiled(ResourceType::Shader, "test.shader"); // hit
    compiler.is_compiled(ResourceType::Shader, "other.shader"); // miss

    assert_eq!(compiler.cache_hit_rate(), 0.5);
}

#[test]
fn test_startup_profiler_creation() {
    let profiler = StartupProfiler::new();
    assert_eq!(profiler.total_time(), 0.0);
    assert_eq!(profiler.phase_count(), 0);
}

#[test]
fn test_startup_profiler_phase() {
    let mut profiler = StartupProfiler::new();
    profiler.begin_phase("init".to_string());
    profiler.advance_time(1.0);
    profiler.end_phase();

    assert_eq!(profiler.get_phase_duration("init"), Some(1.0));
}

#[test]
fn test_startup_profiler_slowest_phase() {
    let mut profiler = StartupProfiler::new();

    profiler.begin_phase("fast".to_string());
    profiler.advance_time(0.5);
    profiler.end_phase();

    profiler.begin_phase("slow".to_string());
    profiler.advance_time(2.0);
    profiler.end_phase();

    let slowest = profiler.get_slowest_phase().unwrap();
    assert_eq!(slowest.name, "slow");
}

#[test]
fn test_lazy_initializer() {
    let mut lazy = LazyInitializer::new(|| 42);
    assert!(!lazy.is_initialized());

    let value = lazy.get();
    assert!(lazy.is_initialized());
    assert_eq!(*value, 42);
}

#[test]
fn test_lazy_initializer_multiple_get() {
    let mut lazy = LazyInitializer::new(|| 42);
    let value1 = lazy.get();
    let value2 = lazy.get();

    assert_eq!(*value1, 42);
    assert_eq!(*value2, 42);
}

#[test]
fn test_startup_priority_manager() {
    let mut manager = StartupPriorityManager::new();
    manager.set_priority("low".to_string(), 1);
    manager.set_priority("high".to_string(), 10);
    manager.set_priority("medium".to_string(), 5);

    assert_eq!(manager.get_next(), Some("high".to_string()));
    assert_eq!(manager.get_next(), Some("medium".to_string()));
    assert_eq!(manager.get_next(), Some("low".to_string()));
}

#[test]
fn test_startup_priority_manager_get_priority() {
    let mut manager = StartupPriorityManager::new();
    manager.set_priority("test".to_string(), 10);

    assert_eq!(manager.get_priority("test"), Some(10));
    assert_eq!(manager.get_priority("other"), None);
}

#[test]
fn test_startup_priority_manager_remaining() {
    let mut manager = StartupPriorityManager::new();
    manager.set_priority("task1".to_string(), 1);
    manager.set_priority("task2".to_string(), 2);

    assert_eq!(manager.remaining_count(), 2);
    manager.get_next();
    assert_eq!(manager.remaining_count(), 1);
}
