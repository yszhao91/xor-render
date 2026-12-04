//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

struct TestMigrator {
    from: u32,
    to: u32,
    transform: fn(&[u8]) -> Vec<u8>,
}

impl Migrator for TestMigrator {
    fn migrate(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        Ok((self.transform)(data))
    }

    fn source_version(&self) -> u32 {
        self.from
    }

    fn target_version(&self) -> u32 {
        self.to
    }
}

#[test]
fn test_migration_manager_creation() {
    let manager = MigrationManager::new(3);
    assert_eq!(manager.current_version(), 3);
}

#[test]
fn test_register_migrator() {
    let mut manager = MigrationManager::new(2);
    let migrator = Box::new(TestMigrator {
        from: 1,
        to: 2,
        transform: |data| data.to_vec(),
    });
    manager.register_migrator(migrator);
    assert!(manager.can_migrate(1, 2));
}

#[test]
fn test_same_version_no_migration() {
    let manager = MigrationManager::new(1);
    let data = b"test";
    let result = manager.migrate_to_current(data, 1).unwrap();
    assert_eq!(result, data);
}

#[test]
fn test_single_step_migration() {
    let mut manager = MigrationManager::new(2);
    manager.register_migrator(Box::new(TestMigrator {
        from: 1,
        to: 2,
        transform: |data| {
            let mut result = data.to_vec();
            result.push(b'!');
            result
        },
    }));

    let data = b"test";
    let result = manager.migrate_to_current(data, 1).unwrap();
    assert_eq!(result, b"test!");
}

#[test]
fn test_multi_step_migration() {
    let mut manager = MigrationManager::new(3);

    manager.register_migrator(Box::new(TestMigrator {
        from: 1,
        to: 2,
        transform: |data| {
            let mut result = data.to_vec();
            result.push(b'A');
            result
        },
    }));

    manager.register_migrator(Box::new(TestMigrator {
        from: 2,
        to: 3,
        transform: |data| {
            let mut result = data.to_vec();
            result.push(b'B');
            result
        },
    }));

    let data = b"test";
    let result = manager.migrate_to_current(data, 1).unwrap();
    assert_eq!(result, b"testAB");
}

#[test]
fn test_future_version_error() {
    let manager = MigrationManager::new(2);
    let data = b"test";
    let result = manager.migrate_to_current(data, 3);
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("future version"));
}

#[test]
fn test_missing_migration_path() {
    let manager = MigrationManager::new(3);
    let data = b"test";
    let result = manager.migrate_to_current(data, 1);
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("No migration path"));
}

#[test]
fn test_can_migrate() {
    let mut manager = MigrationManager::new(3);

    manager.register_migrator(Box::new(TestMigrator {
        from: 1,
        to: 2,
        transform: |data| data.to_vec(),
    }));

    manager.register_migrator(Box::new(TestMigrator {
        from: 2,
        to: 3,
        transform: |data| data.to_vec(),
    }));

    assert!(manager.can_migrate(1, 3));
    assert!(manager.can_migrate(2, 3));
    assert!(manager.can_migrate(3, 3));
    assert!(!manager.can_migrate(1, 4));
}

#[test]
fn test_alternative_path() {
    let mut manager = MigrationManager::new(3);

    // 路径1: 1->2->3
    manager.register_migrator(Box::new(TestMigrator {
        from: 1,
        to: 2,
        transform: |data| {
            let mut result = data.to_vec();
            result.push(b'A');
            result
        },
    }));

    manager.register_migrator(Box::new(TestMigrator {
        from: 2,
        to: 3,
        transform: |data| {
            let mut result = data.to_vec();
            result.push(b'B');
            result
        },
    }));

    // 路径2: 1->3 (直接跳转)
    manager.register_migrator(Box::new(TestMigrator {
        from: 1,
        to: 3,
        transform: |data| {
            let mut result = data.to_vec();
            result.push(b'C');
            result
        },
    }));

    let data = b"test";
    let result = manager.migrate_to_current(data, 1).unwrap();
    // BFS会找到最短路径 1->3
    assert_eq!(result, b"testC");
}

#[test]
fn test_complex_migration_graph() {
    let mut manager = MigrationManager::new(5);

    // 构建复杂迁移图
    manager.register_migrator(Box::new(TestMigrator {
        from: 1,
        to: 2,
        transform: |data| data.to_vec(),
    }));

    manager.register_migrator(Box::new(TestMigrator {
        from: 1,
        to: 3,
        transform: |data| data.to_vec(),
    }));

    manager.register_migrator(Box::new(TestMigrator {
        from: 2,
        to: 4,
        transform: |data| data.to_vec(),
    }));

    manager.register_migrator(Box::new(TestMigrator {
        from: 3,
        to: 5,
        transform: |data| data.to_vec(),
    }));

    manager.register_migrator(Box::new(TestMigrator {
        from: 4,
        to: 5,
        transform: |data| data.to_vec(),
    }));

    assert!(manager.can_migrate(1, 5));
    assert!(manager.can_migrate(2, 5));
    assert!(manager.can_migrate(3, 5));
}
