# JVM 当前版本审查裁定

审查版本为 `b6aed900c0e5ee1ca5f5ee3bfbd7f72272ff048e`。原版 core 与 cli 的 1,307 个 JUnit 方法全部执行。通用宿主的 55 个原方法，以及含通用观察的 18 个混合原方法，使用同一份未修改的归档重新构建和执行。三个模块的 91 个 Java 实现文件逐名登记，其中 63 个沿用同摘要历史记录，12 个有新记录，16 个属于设备专属实现。混合类只将提供给通用注册表的身份部分纳入语言宿主范围。[当前文件及方法范围](evidence/current-source-review-20261127-r02.json) · [原版宿主 XML 核对](evidence/current-host-junit-b6aed90-20261127-r01.json)

## 资源审查发现

- **高，宏快照与记录表。** 在历史定义很多的交互会话，`compiler.rs` 的 Realm 复制了既有宏槽和记录描述符。只读提交出现与历史数据量相关的额外分配。宏槽改为只读共享，首次写入检查容量与工作；记录按需共享，导入与重导出检查文本开销。保留字节、工作量、取消和回滚专项。[宏槽复现](evidence/macro-slots-baseline-calibrated-20261127-r01.json) · [记录表复现](evidence/realm-records-baseline-20261127-r01-failed.json)
- **高，捕获、模板与定义来源。** `compiler/syntax_case.rs` 的语法包装以及 `syntax_rules.rs` 的模板捕获和来源表在复制前需要预留额度。4,096 字节来源键与 2,048 个区域的反例，在旧版观察到两个计数均为零。公开的模板修复 SDK 通过了同版本工作区测试、差分及端侧仿真。[语法包装](evidence/focused-syntax-wrapper-20261127-r01.json) · [模板来源表](evidence/template-tables-baseline-20261127-r01.json) · [平台验收](evidence/template-release-platform-20261127-r01.json)
- **高，模板绑定及省略号收集。** `compiler/syntax_rules.rs::collect_identifiers` 持有一个 32 KiB 的运行时名字，遍历 257 个同键引用后仍记录零字节、零工作。另一个 1,024 元素的列表及点尾也绕过节点工作额度。新实现借用规范名、提前登记实际持有存储和比较工作。定向测试覆盖同键首次绑定、后续省略号、字节拒绝与点尾遍历。[旧版失败](evidence/collect-bindings-baseline-20261127-r01.json)
- **中，定义绑定的相等比较。** `compiler.rs::definition_reference` 比较了两份独立的 8 KiB 文本，在仅有 4,096 单位工作额度时仍然成功。修复保留借用，区分指针相同、长度不同及同长度的逐字节比较。低工作额度拒绝，恢复额度后成功且没有文本分配。[比较反例](evidence/collect-bindings-comparison-20261127-r02.json)
- **高，物理分配拒绝。** 在指定 Linux 主机上，`Vm::start_named` 创建共享账本、`Error::with_span` 附加来源、`Error::host` 保存原因、`Error::new` 构造消息时分别拒绝一次实际分配。四个正常对照都完成，拒绝时都有相应调用栈并以 SIGABRT 结束。该主机本次请求分别为 88、72、24、14 字节。宿主需按进程终止处理这些路径；MCU 固件另有分配失败终止策略。T04-04 继续负责低内存恢复和支持边界。[八个子进程的原始结果与复现源码](evidence/physical-contract-20261127-r02.json)

## 任务裁定

T00-04 的退出条件是修改模块和发现可追溯、原版测试完整执行、已提出的缺陷结论可复核。以上发现均有实现位置、触发条件、影响和裁定。T02-02、T04-03、T04-04 分别承担累计预算、可暂停性和物理低内存合同。T05-04、T05-05 仍需真实设备。基线或范围内源码再次变化时，重新核对受影响文件、原版方法与对照证据。
