//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_ref_counted_basic() {
    let handle = ResourceHandle::new(
        "test_data",
        100,
        ResourceLifetime::OnDemand,
        ResourcePriority::Normal,
    );

    assert_eq!(handle.ref_count(), 1);
    assert_eq!(handle.get(), &"test_data");
}

#[test]
fn test_ref_counted_add_release() {
    let handle = ResourceHandle::new(
        42,
        100,
        ResourceLifetime::OnDemand,
        ResourcePriority::Normal,
    );

    handle.add_ref();
    assert_eq!(handle.ref_count(), 2);

    let count = handle.release();
    assert_eq!(count, 1);
}

#[test]
fn test_ref_counted_clone() {
    let handle1 = ResourceHandle::new(
        "data",
        100,
        ResourceLifetime::OnDemand,
        ResourcePriority::Normal,
    );

    let handle2 = handle1.clone();
    assert_eq!(handle1.ref_count(), 2);
    assert_eq!(handle2.ref_count(), 2);
}

#[test]
fn test_memory_budget_allocate() {
    let budget = MemoryBudget::new(1000);

    assert!(budget.allocate(500).is_ok());
    assert_eq!(budget.used(), 500);
    assert_eq!(budget.available(), 500);
}

#[test]
fn test_memory_budget_free() {
    let budget = MemoryBudget::new(1000);

    budget.allocate(500).unwrap();
    budget.free(200);

    assert_eq!(budget.used(), 300);
    assert_eq!(budget.available(), 700);
}

#[test]
fn test_memory_budget_overflow() {
    let budget = MemoryBudget::new(1000);

    budget.allocate(800).unwrap();
    let result = budget.allocate(300);

    assert!(result.is_err());
}

#[test]
fn test_memory_budget_reserve() {
    let budget = MemoryBudget::new(1000);

    assert!(budget.reserve(300).is_ok());
    assert_eq!(budget.available(), 700);

    budget.unreserve(300);
    assert_eq!(budget.available(), 1000);
}

#[test]
fn test_resource_lifetime() {
    let handle = ResourceHandle::new(
        "data",
        100,
        ResourceLifetime::Resident,
        ResourcePriority::High,
    );

    assert_eq!(handle.lifetime(), ResourceLifetime::Resident);
    assert_eq!(handle.priority(), ResourcePriority::High);
}

#[test]
fn test_resource_priority_ordering() {
    assert!(ResourcePriority::Critical > ResourcePriority::High);
    assert!(ResourcePriority::High > ResourcePriority::Normal);
    assert!(ResourcePriority::Normal > ResourcePriority::Low);
}

#[test]
fn test_resource_stats_tracking() {
    let mut stats = ResourceStats::new();

    stats.add_resource(ResourceLifetime::OnDemand, ResourcePriority::Normal, 100);
    assert_eq!(stats.total_resources, 1);
    assert_eq!(stats.total_memory, 100);
    assert_eq!(stats.on_demand_count, 1);
    assert_eq!(stats.normal_count, 1);
}

#[test]
fn test_resource_stats_remove() {
    let mut stats = ResourceStats::new();

    stats.add_resource(ResourceLifetime::OnDemand, ResourcePriority::Normal, 100);
    stats.remove_resource(ResourceLifetime::OnDemand, ResourcePriority::Normal, 100);

    assert_eq!(stats.total_resources, 0);
    assert_eq!(stats.total_memory, 0);
}

#[test]
fn test_resource_manager_add() {
    let manager = ResourceManager::<&str>::new(1000);

    let _handle = manager
        .add_resource(
            "data",
            100,
            ResourceLifetime::OnDemand,
            ResourcePriority::Normal,
        )
        .unwrap();

    assert_eq!(manager.used_memory(), 100);
    assert_eq!(manager.stats().total_resources, 1);
}

#[test]
fn test_resource_manager_remove() {
    let manager = ResourceManager::<&str>::new(1000);

    let handle = manager
        .add_resource(
            "data",
            100,
            ResourceLifetime::OnDemand,
            ResourcePriority::Normal,
        )
        .unwrap();

    manager.remove_resource(&handle);

    assert_eq!(manager.used_memory(), 0);
    assert_eq!(manager.stats().total_resources, 0);
}

#[test]
fn test_resource_manager_budget() {
    let manager = ResourceManager::<&str>::new(500);

    manager
        .add_resource(
            "data1",
            300,
            ResourceLifetime::OnDemand,
            ResourcePriority::Normal,
        )
        .unwrap();

    let result = manager.add_resource(
        "data2",
        300,
        ResourceLifetime::OnDemand,
        ResourcePriority::Normal,
    );

    assert!(result.is_err());
}

#[test]
fn test_resource_handle_drop() {
    let handle = ResourceHandle::new(
        "data",
        100,
        ResourceLifetime::OnDemand,
        ResourcePriority::Normal,
    );

    let initial_count = handle.ref_count();
    {
        let _handle2 = handle.clone();
        assert_eq!(handle.ref_count(), initial_count + 1);
    }
    assert_eq!(handle.ref_count(), initial_count);
}
