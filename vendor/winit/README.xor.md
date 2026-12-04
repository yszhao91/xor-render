# Winit 0.30.13：原滚轮事件上下文的有限修复

唯一来源是 [winit 0.30.13 官方发布包](https://crates.io/crates/winit/0.30.13)，上游提交 `e9809ef54b18499bb4f2cac945719ecc2a61061b`。
原包 SHA256 为 `a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`。
原 217 个文件、2,680,680 字节的逐文件身份见 [UPSTREAM.json](UPSTREAM.json)，原 Apache-2.0 [LICENSE](LICENSE) 完整保留。
版本、依赖与 features 保持不变；workspace 原 `[patch.crates-io]` 使所有消费者使用这一份依赖，根 Cargo.lock 仍是产品构建锁。
不修改 Cargo 缓存、用户工具安装或 UE 安装目录。本包自带 Cargo.lock 只保上游原件，不另起依赖图。

原 winit `WindowEvent::MouseWheel` 未保留 Windows `WM_MOUSEWHEEL/WM_MOUSEHWHEEL` 在 `lParam` 携带的事件位置，导致快速移鼠标后滚轮可能使用前一次 CursorMoved 的位置。
本片只给原 `WindowEvent::MouseWheel` 加 `Option<MouseWheelPointer>`，把客户区物理像素、事件时 DPI 比例和修饰键作为不可拆分的上下文传递。
Windows 在可能重入的 `update_modifiers` 前读取原 `lParam`、`wParam` 和当前线程键盘状态，保留横滚原符号；失败明确输出错误并拒绝该事件，不回退旧光标。
事件仍走上游原 `send_event`、`event_buffer` 和窗口生命周期；没有第二消息队列、Subclass、Proxy补发、伪造 DeviceId 或假 CursorMoved。
其他平台机械填 `None` 保原行为，未宣称这些平台已增强。原 DeviceEvent 及游戏输入能力不扩大。

这是公开 Rust 事件的源码接口扩展：直接构造 MouseWheel 的消费者须显式提供 pointer，仓库内构造已适配；不宣称未重编译的外部插件具备二进制兼容性。根锁文件当前只有这一份 winit，未来更新依赖时必须核对 patch 仍被所有消费者采用。

Xor UI 的唯一 WinitEventAdapter 使用上下文的 DPI 换算位置及 PixelDelta；LineDelta 保持行单位。
原 UiEvent::Wheel 同步携带修饰键，命令行逻辑输入沿同字段合同；普通指针、焦点、窗口关闭、主窗/浮窗/设置窗均保原路径。
新增测试覆盖原 runner 的重入 Down→Wheel→Up→Focus 顺序、事件完整上下文、16种修饰键、DPI/横滚及非法上下文拒绝。
源码和测试候选不代表运行验收通过；真实无等待 Move+Wheel、修饰键、捕获和恢复浮窗由主线统一验证，保留首错原件。

差异及 before/after SHA 见 [PATCHES.json](PATCHES.json) 与 [xor-wheel-pointer.patch](xor-wheel-pointer.patch)。
第三方大文件保留原作者结构和格式，属法条第55条第三方限制例外；Xor新增叶遵守300行预算。
本目录只维护这一项窄修复；禁止借此夹带窗口、键盘、IME、渲染或其它输入改造。
回收条件：上游提供等效完整滚轮上下文，统一升级后通过同样原队列顺序与真实窗口输入验收，再删除本地补丁；不能仅按版本号升级宣称修复。
