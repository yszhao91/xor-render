# Naga 29.0.1：受控的统一编译核

基线是官方发布单包，不是整个wgpu仓库；官方VCS为`923b896955655600c38ac93d6e9ae26845682f80`。
压缩包SHA256、逐文件原始SHA和许可证见[UPSTREAM.json](UPSTREAM.json)、LICENSE.MIT、LICENSE.APACHE。
不修改Cargo registry、工具安装或UE安装目录；workspace根path patch使XSL、oil、wgpu/bridge/core/hal共用同一个Naga类型。
版本及features保留29.0.1，根Cargo.lock仍是产品唯一构建依赖锁；本包附带的上游Cargo.lock仅是来源原件，不单独构建。

官方同29补丁版仍缺extractBits/insertBits常量求值。采用固定上游提交
`103a70e581e2ed14ea1fb4edbe377fd8acba7b52`的最小相关回移，另补其尚未解决的override位区间资格。
不能整份替换trunk evaluator，不引入第二parser/解释器，不扩大Naga公共IR字段或并行链接另一个版本。
当前已安装并有限验收四源回移。实际差异见[PATCHES.json](PATCHES.json)及[xor-bitfields.patch](xor-bitfields.patch)。
官方103a70e5补丁仅为来源参考：它还包含本片未引入的faceForward/reflect/refract，并明确遗留override越界；
本地另补阶段资格、let/phony纯根及特化结果隔离、真实类型宽度与Constant跨arena取值，不冒称原样套用官方补丁。
`UPSTREAM.json`始终记录158文件、4,608,410B的官方原件；修改后的四源有独立after SHA，不能使用官方包checksum标记修改后目录。
首次失败与修复过程保留；最终固定八包3925/0/502、两API真实GPU及离源产品通过，完整CTS与性能仍开放。
正式范围及原件见[有限节点回执](../../process/reviews/XSL_BITFIELDS_SHARED_EVALUATOR_HOT_RELOAD_2026-11-07.md)。

第三方大文件保留原结构和版权，不为300行预算机械拆分；这是法条第55条所要求的第三方限制例外记录。
Xor新增适配、测试和胶水仍遵守原规模预算；修改范围与逐文件before/after、补丁和准入证据必须在验收时封存。
唯一公共compiler fingerprint须覆盖实际变更源，旧编译语义的包明确拒绝，不增加旧包双解码。

回收条件：同系列官方版完整修复且通过既有CPU、动态GPU、离源产品和原来源资格门后，退役本地回移；
或在统一wgpu/Naga升级节点收回。不能只因官方版本号更新便删资格/向量/alias测试，也不能长期追加无关修改。

## 后续 normalized pack 动态后端修复

正常Native产品已观察到HLSL/SPIR-V normalized pack负半格数值不符。
本地修复改为显式bias+floor，再保原mask/位序；四重载的bits/signed规格由一个proc目录共享。
来源、逐源before/after及后续差异见[PATCHES-normalized.json](PATCHES-normalized.json)与[xor-normalized-pack.patch](xor-normalized-pack.patch)。
前述PATCHES.json/xor-bitfields.patch是Node9历史补丁原件；其proc/mod.rs后续值以normalized记录为准，不覆写历史。
全部实际后端和辅助源码计入唯一Core fingerprint。当前已通过固定八包3928/0/505、严格Clippy、
原双API Compute同输入及Fragment完整读回验收；详见[有限节点回执](../../process/reviews/XSL_NORMALIZED_PACKING_BACKENDS_2026-11-07.md)。
GLSL/MSL仍为同类风险、设备未测，不将两平台修复冒充所有backend完成。

## 数值常量求值的后续有限补全

Python34名入口复用同一Naga求值Owner，三个几何常量算法来自固定103a70e5，pack/quantize补在原evaluator。
normalized常量与后端共享proc/normalized唯一规格，不复制bits/scale/signed目录；HLSL/SPV后端修复原字节保留。
后续来源与当前after见[PATCHES-numeric.json](PATCHES-numeric.json)、[xor-numeric-builtins.patch](xor-numeric-builtins.patch)。
以前PATCHES及两个diff仍是独立历史原件，不覆写首错；涉及两个proc目录当前值以numeric记录为准。
本组有限验收：固定八包3952/0/505、严格Clippy零警告，正常App与离源Runtime两API共10次GPU完整数值通过。
Core三处等值测试字面量改为精确位模式后独立复验，其余七包EXE保持；来源回放166文件逐字节相符。
见[实际范围及原件](../../process/reviews/XSL_PYTHON_NUMERIC_TARGETS_2026-11-07.md)。
完整f16、其余内建/全部输入及CTS、GLSL/MSL与专业性能仍开放，不据34名宣称全部WGSL内建已覆盖。

## 四个Python数值入口与原共同核（候选未验收）

同形32位bitcast和f32 ldexp常量补在原Evaluator；packed-dot沿原算法，不复制前端解释器。
独立指数资格仍由原WGSL Front/override特化投影到同一Evaluator规则，不把运行期let降为常量。
正常入口证实的32位vec2→vec4误接受在原Front核目标shape，不靠Python单独拦截。
来源/差异见[独立补丁记录](PATCHES-four-numeric.json)和[单一diff](xor-four-numeric.patch)；旧UPSTREAM与补丁历史保留。
当前仅RAW和格式检查；实际CPU/GPU/normal产品等待Root。f16重打包、其余重载/CTS仍开放。

## 构建脚本的文件变更边界（候选未验收）

原build.rs只按Cargo提供的feature/target生成cfg；未声明watch导致README等文档也触发整包重建。
本地仅添加显式build.rs文件watch，原cfg_aliases宏字节及所有Rust编译/校验路径不变。
见[独立来源与准入记录](PATCHES-build-watch.json)及[单一补丁](xor-build-watch.patch)；不覆盖既有语义补丁或UPSTREAM原件。
跨feature/target/依赖触发、相同cfg输出与doc-only不重建仍待独立构建验收，不据静态补丁宣称已节省时间。

## ldexp合法128的HLSL动态边界（修复候选）

正常双语言数值流程已观察DX12在.5/minNormal/±0与k128的四词错误；同包Vulkan两消费者正确。
官方DXC固定版本源码把HLSL ldexp降为先exp2再乘，2^128中间溢出与WGSL合法有限结果不符。
只在原HLSL WrappedMath发f32有类型helper，拆127与最后乘2，并局部precise防重关联；不改数据/允许集合或CPU阶段规则。
来源和单补丁见[独立记录](PATCHES-ldexp-hlsl.json)与[diff](xor-ldexp-hlsl.patch)。SPV/GLSL/MSL不作预防修改。
当前RAW/格式通过，真实同输入复验待Root；不以CPU或源码检查冒已修复GPU。

## f16常量非有限值的共同Literal检查（修复候选）

R16真实CPU暴露：函数体`f16(70000.0f)`经原Evaluator成为F16(inf)，原check_literal_value只覆盖F32/F64，误放行。
原NaN/Infinity两个match补F16，并在原F16 TryFromAbstract核检查转换前X的finite range，65505等即使舍入为MAX也拒绝；原cast共用该核和half2.7.1转换primitive，实际Storage运行期As保合法，不加Python求值。
同一真实修改源纳入Core compiler fingerprint，因而此修复后的旧CoreFP发布包应按原身份门拒绝，不捏造兼容版本。
来源、首错和补丁见[记录](PATCHES-f16-finiteness.json)与[diff](xor-f16-finiteness.patch)；当前仅RAW，正式CPU/正常App同源前后验收待Root。

## 原生 binary16 位重组

锁定 WGSL 允许单个 32 位数值与两个 binary16 分量、两个 32 位数值与四个 binary16 分量双向重组。两语种统一用 WGSL 前端、同一常量求值和校验。常量保原始位序并走 Literal 非有限校验；运行时 Vulkan 发 `OpBitcast`，DX12 SM6.2 用 `asfloat16` 和 `asuint16` 及整数位拼接。位重组与数值 `pack2x16float` 保持独立。

逐叶来源、回放和边界见 [供应记录](PATCHES-native-f16-bitcast.json) 与 [补丁](xor-native-f16-bitcast.patch)。十八个实现叶计入唯一共同编译指纹，旧包按原合同提示重建。GLSL 原明确拒绝真 f16 的范围不变；Metal、SPIR-V 导入与完整 WGSL CTS 另验。
