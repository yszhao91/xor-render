# naga_oil 0.22.0：统一IR重映射Owner的受控确定性修复

官方发布VCS为`bc444c82bb593ede94c55cdbf799e9743800843e`；原包checksum、逐文件原SHA见UPSTREAM.json，双许可证完整保留。
根path patch让XSL只有这一份naga_oil实现，继续使用同一受控Naga29.0.1；不修改Cargo registry/安装目录，不新增linker/IR缓存。
当前最小修复仅src/redirect.rs：按固定上游提交`32fc887e548ca9d67ba8a6beeed60abb9fda21b7`把requirements HashMap换为IndexMap。
它保持原arena插入序、原依赖/调用替换/DerivedModule remap算法、签名/错误门；只去除哈希随机种子对发射顺序的影响。
现成indexmap依赖已在0.22包中，不新增依赖版本、shader语言ABI或全局缓存键规则；保default-features=false。
上游该提交Cargo已0.23/Naga30，所以仅回移这一源补丁，不能整commit替换项目的统一Naga29图。
原文件/after SHA、官方redirect SHA和Rust token等价核对见PATCHES.json，最小diff见xor-determinism.patch。
UPSTREAM.json记录原始官方文件，不把已修文件伪称官方原包；本目录没有官方包的checksum标记。
随包Cargo.lock仅作来源原件，产品唯一依赖锁仍是workspace根Cargo.lock；禁止在本包另开target/单独构建。

本回移已通过有限同版CPU/双API GPU与增量冷窗验收，范围和限制见[正式回执](../../process/reviews/XSL_DETERMINISTIC_HOST_COMPILATION_2026-11-07.md)。
整体首编、帧时、RSS/物理VRAM仍未签收。
唯一compiler fingerprint需纳原来源、真实redirect.rs/derive.rs；原cook/current-only拒绝门随该Owner一致更新，不增加双解码兼容层。
第三方原大型代码/fixture保版权及原结构，按法条55第三方限制例外登记，不为300行预算机械拆分；Xor新增胶水/测试仍守原预算。
回收条件：统一wgpu/Naga升级节点采用包含相同修复的官方版本且原Oracle全过后，删除本地回移；不长期叠加无关修改。

`.gitattributes`是本项目新增的Git保字节元数据：`* -text`保留官方源与最小补丁原字节，只有本README采用LF；它不是官方源码、Shader语义或第二重映射实现。
