//! 每个进程固定一组着色与目标布局。开关只影响完整的单采样直通对照。
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct Kernel {
    pub id: bool,
    pub visible: bool,
    pub pages: bool,
    pub foliage: bool,
    pub atlas: bool,
    pub tile: bool,
    pub dirty: bool,
}

pub(in crate::canvas_wgpu::scene) fn selected() -> &'static Kernel {
    static KERNEL: std::sync::OnceLock<Kernel> = std::sync::OnceLock::new();
    KERNEL.get_or_init(|| {
        if std::env::var("XOR_RENDER_SPLIT_LIGHT").as_deref() != Ok("lean-all")
            || std::env::var("XOR_RENDER_SURFACE_FLOW").as_deref() != Ok("full")
        {
            return Kernel::default();
        }
        let mode = std::env::var("XOR_RENDER_SURFACE_KERNEL").unwrap_or_default();
        let flag = |key| mode.split('+').any(|s| s == key);
        Kernel {
            id: flag("id"),
            visible: flag("visible"),
            pages: flag("pages"),
            foliage: flag("foliage"),
            atlas: flag("atlas"),
            tile: flag("tile"),
            dirty: flag("dirty"),
        }
    })
}

/// 同版对照只改变计算调度，控制页的写时复制与渲染模式无关。
pub(in crate::canvas_wgpu::scene) fn shared_terrain() -> bool {
    matches!(
        std::env::var("XOR_RENDER_TERRAIN_PLAN").as_deref(),
        Ok("pages" | "static")
    )
}

pub(in crate::canvas_wgpu::scene) fn scheduled_frame() -> bool {
    std::env::var("XOR_RENDER_TERRAIN_PLAN").as_deref() == Ok("pages")
}

/// 仅在冷启动选择同精度着色器调度。窗口和离屏使用同一生成器，独立于查询特性。
pub(in crate::canvas_wgpu::scene) fn specialized_wind() -> bool {
    std::env::var_os("XOR_RENDER_OPAQUE_WIND").is_some_and(|v| v == "1")
}
