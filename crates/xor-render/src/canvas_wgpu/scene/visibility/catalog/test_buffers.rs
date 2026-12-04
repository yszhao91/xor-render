//! 测试观察者克隆实际句柄时同步持有凭证；比较仅使用GPU身份，不改变生产寿命。
use crate::canvas_wgpu::resource_budget::ResourceLease;

#[derive(Debug, Clone)]
pub(in crate::canvas_wgpu::scene) struct VisibilityTestBuffers {
    buffers: [wgpu::Buffer; 4],
    _leases: [ResourceLease; 4],
}

impl VisibilityTestBuffers {
    pub(super) fn new(scene: &super::VisibilityScene) -> Self {
        let hierarchy = scene.hierarchy.as_ref().unwrap();
        Self {
            buffers: [
                scene.catalog.clone(),
                scene.visible.clone(),
                scene.args.clone(),
                hierarchy.buffer().clone(),
            ],
            _leases: [
                scene.leases.catalog.clone(),
                scene.leases.visible.clone(),
                scene.leases.args.clone(),
                hierarchy.lease.clone(),
            ],
        }
    }
}

impl std::ops::Deref for VisibilityTestBuffers {
    type Target = [wgpu::Buffer; 4];
    fn deref(&self) -> &Self::Target {
        &self.buffers
    }
}

impl PartialEq for VisibilityTestBuffers {
    fn eq(&self, other: &Self) -> bool {
        self.buffers == other.buffers
    }
}
impl Eq for VisibilityTestBuffers {}

impl<'a> IntoIterator for &'a VisibilityTestBuffers {
    type Item = &'a wgpu::Buffer;
    type IntoIter = std::slice::Iter<'a, wgpu::Buffer>;
    fn into_iter(self) -> Self::IntoIter {
        self.buffers.iter()
    }
}
