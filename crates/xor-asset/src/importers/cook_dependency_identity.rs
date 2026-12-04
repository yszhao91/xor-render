//! 内置通用 Cook 身份链使用的构建依赖声明；不读取运行时文件或保存宿主路径。
include!(concat!(env!("OUT_DIR"), "/cook_dependency_lock.rs"));

/// 构建宿主是否为当前编译提供了依赖锁。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookDependencyIdentity {
    /// 没有配置；依赖此身份的内置导入器保留实际导入，但不持久复用产物。
    NotConfigured,
    /// 已校验结构并绑定指定锁原字节；宿主负责它确为本次实际解析的锁。
    Configured {
        /// 锁文件内容 SHA256，不包含宿主路径。
        lock_sha256: [u8; 32],
    },
}

/// 查询构建时依赖身份；显式无效配置会阻止构建，不产生静默降级状态。
/// 此接口不认证任意插件或进程中的全部动态依赖。
pub fn cook_dependency_identity() -> CookDependencyIdentity {
    match DEPENDENCY_LOCK_SHA256 {
        Some(lock_sha256) => CookDependencyIdentity::Configured { lock_sha256 },
        None => CookDependencyIdentity::NotConfigured,
    }
}

pub(super) fn digest() -> Option<[u8; 32]> {
    DEPENDENCY_LOCK_SHA256
}
