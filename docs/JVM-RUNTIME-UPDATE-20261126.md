# JVM 运行时增量和 Rust 行为对照

本次比较对象是 2026 年 11 月 26 日读取的 JVM 工作树。其 Git HEAD 仍为
`3d52ab363387b18415b5e49b2401c0f810ca2ea2`，仅记录提交号会漏掉本地修改。
源清单逐文件保存变更前后的 SHA-256。远端先复原 348 文件的冻结版本，再应用先前批准的
assert 与确定性数学补丁，最后应用本轮非业务增量并校验结果。原 JVM 工作树保持只读。

## 新增合同

- **多次续延调用。** JVM 的 `Engine.copyTargets` 给休眠调用者打共享标记，恢复 Caller 时复制可写帧。独立的程序计数器和操作数保留每次捕获的部分计算结果，已捕获 Scheme 对象仍共享身份。Rust 沿用自己的控制快照、受管句柄和恢复路径。六个测试覆盖连续重入、同级快照、共享可变向量、后续捕获、多个返回值及 guard 正常路径。
- **异步立即完成。** JVM 移除了八槽通知队列，由 token 的完成状态决定是否唤醒和恢复。Rust 的 `PendingToken::publish` 在锁内检查状态、记录结果并通知所有者。测试执行 1000 次操作，每次第一次提交成功、第二次提交被拒绝，最终求和 500500、关闭 1000 次、取消 0 次。
- **工作预算归属。** JVM 解释循环直接向所属 `ResourceBudget.consumeWork` 收费，保留负数、所有者和剩余额度检查。Rust 的 `Vm::charge_work` 检查取消并向当前 VM 的账本收费。两端的可观察结果、资源约束及清理行为分别验证，内部分配次数和调度耗时另行测量。

六个续延测试与一个宿主测试共含 12 条显式断言。Java AST 清单另登记嵌套的
`finish(fiber)`，共 13 个登记点。原 4236 项和既有 assert 增量各自保留分母。
两个上游公共语料文件另有 10 个程序，进入完整差分的 1081 个程序。共享示例
`tail-sum-display.ss` 输出两行 `Hello World` 与 `5000050000` 并返回退出码 0。
`closure-and-values.ss` 返回 `(41 42)`。

## 字节向量

多项参数同时非法时，程序可以观察到首先报告的错误。29 个带独立预期的程序中，
原 Rust 实现与新版 JVM 有 19 个差异。修复后 29 个全部通过。

- 定长字段先检查下标和原生对齐，通用宽度字段先检查字节向量。实现支持的字段下标有 20 位非负上限，缓冲区边界在参数检查之后验证。
- 原生 IEEE 写入在取得字节向量和检查字节序前先校验数值。基础 u8 操作使用其单独的 JVM 绑定顺序。不能按一个通用顺序合并所有入口。
- 字节向量复制、整数列表转换、UTF 解码和填充分别保留各自的参数顺序。测试同时核对错误码、合法大小端读写及同一 VM 出错后再次求值。

## 复验

以下命令在 Rust 项目根目录调用指定远端私有环境。`--report` 和 `--batch` 使用新的批次名。

```sh
bash tools/remote.sh run python3 tools/run_jvm_review.py --runtime-update --report docs/evidence/jvm-update-repeat-01.json
bash tools/remote.sh run python3 tools/run_runtime_delta_tests.py --batch runtime-repeat-01 --junit docs/evidence/jvm-update-repeat-01.json
bash tools/remote.sh run python3 tools/compat.py --frozen --full --runtime-update --java-home .env/jdk --report docs/evidence/diff-update-repeat-01.json
```

真机板测、全域 OOM、长操作暂停和其他未关闭任务继续使用项目清单的独立验收条件。

[来源摘要](../compat/jvm-runtime-upstream-20261126.json) · [任务与当前证据](TASKS.md)
