# JVM 对标与 Rust 验收交接

## 2026-12-09 · JVM 8968ea3

从 Rust 仓库根目录解析 `../languages/parrot-scheme-jvm`。本批工作树与 JVM 的 `main` 提交 `8968ea38434bd50e84cfef4965bc55618976a1d6` 一致。已逐个核对 586 个文件的内容和模式，快照归档 SHA-256 为 `a6d2ea14378db3987c47e38caad13baccfad533ba214c706beba1f4f9361a6c8`。[来源配置](../../compat/current-jvm-source.json) · [审查清单](../JVM-FILE-REVIEW.md)

**临时标识符修订**涉及 12 个 Rust 文件。在指定远端用同一份源码运行，std 3,499 项、no_std 2,931 项、共享程序 1,372 项、迁移断言 4,614 项、分配拒绝 112 项及 M7 仿真 34 项均已通过。规范索引关联 748 个声明、473 条义务和 1,204 个 Rust 测试入口。七份原始报告和 381 个源码摘要已绑定至同一保存记录。[源码与证据](evidence/jvm-reader-lexical-8968ea3-r01-temporary-storage-verified-source/report.json) · [规范索引](../reference/r6rs-current-index.json)

**复制分配审查**在上一版已制包的 SDK 上，对两种配置各测 34 个样本。标量规则复制在 std 实测申请两次，共 592 字节。每种配置新归类 26 个调用位置，尚有 std 63、no_std 68 个位置待分类。已测量分配的位置还需分别验证调用时的拒绝与恢复。[审查记录](evidence/jvm-reader-lexical-8968ea3-r01-clone-rules-and-cursors/report.json)

调试器、来源对象与求值结果又在两种配置各完成 26 项复制探针，各归类 11 个调用位置。该 SDK 的待分类数现为 std 52、no_std 57。临时标识符修订的 381 个源码摘要已与指定远端构建根目录逐项核对。[复制清单](evidence/jvm-reader-lexical-8968ea3-r01-clone-debug-and-source/report.json) · [构建目录保存点](evidence/jvm-reader-lexical-8968ea3-r01-temporary-storage-promoted/report.json)

**续接顺序**

1. 检查指定 JVM 工作树、提交和已冻结清单。变化时先生成新快照并记录增删，再按差异选择专项。
2. 逐项核对上一版判环修复的发行归档。查看 `T06-04.649` 的最新记录，使用对应源码的 ARM、M7、摘要和两小时长稳结果。[总任务清单](../TASKS.md)
3. 临时标识符修订已有独立工作区 `.env/syntax-temporaries-8968ea3-r01`。本批的判定依据位于远端 `.runtime/syntax-temporaries-8968ea3-r01` 与 `docs/evidence`。后续制包按对应清单核对源码、SDK 和重放日志。
4. 继续核验长循环的可暂停性及低内存失败恢复。MCU、RK3576 真机、板上性能及生产签名分别等待设备和发布方材料。[执行计划](../EXECUTION-PLAN.md)
