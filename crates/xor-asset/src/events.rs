use std::path::PathBuf;

/// 中文说明：ResourceEvent 表示资源变更事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceEvent {
    /// 中文说明：资源文件被创建。
    Created(PathBuf),
    /// 中文说明：资源文件被修改。
    Modified(PathBuf),
    /// 中文说明：资源文件被删除。
    Deleted(PathBuf),
}

impl ResourceEvent {
    /// 中文说明：获取事件关联的文件路径。
    pub fn path(&self) -> &PathBuf {
        match self {
            ResourceEvent::Created(path) => path,
            ResourceEvent::Modified(path) => path,
            ResourceEvent::Deleted(path) => path,
        }
    }

    /// 中文说明：检查是否为创建事件。
    pub fn is_created(&self) -> bool {
        matches!(self, ResourceEvent::Created(_))
    }

    /// 中文说明：检查是否为修改事件。
    pub fn is_modified(&self) -> bool {
        matches!(self, ResourceEvent::Modified(_))
    }

    /// 中文说明：检查是否为删除事件。
    pub fn is_deleted(&self) -> bool {
        matches!(self, ResourceEvent::Deleted(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_event_path() {
        let path = PathBuf::from("test.txt");
        let event = ResourceEvent::Modified(path.clone());
        assert_eq!(event.path(), &path);
    }

    #[test]
    fn resource_event_type_checks() {
        let created = ResourceEvent::Created(PathBuf::from("test.txt"));
        assert!(created.is_created());
        assert!(!created.is_modified());
        assert!(!created.is_deleted());

        let modified = ResourceEvent::Modified(PathBuf::from("test.txt"));
        assert!(modified.is_modified());

        let deleted = ResourceEvent::Deleted(PathBuf::from("test.txt"));
        assert!(deleted.is_deleted());
    }
}
