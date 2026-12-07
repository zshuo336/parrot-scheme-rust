# 库解析上限与会话累计合同

本说明记录冻结JVM的库解析政策及Rust对应设计。数字是本项目的兼容限制，
不是R6RS对其他实现的统一容量要求。实现变更与通过证据分别记录；最新结果以
`docs/TASKS.md`、进度页及不可变原始报告为准。

## 共同计数器

冻结JVM的一个`Libraries`解析器用同一计数器记录库声明和导入集解析：

- 注册一个通过相应检查的用户库声明时递增；递增后超过1024返回`library`错误。
- 解析一个实际导入集时递增；递增后超过10000返回`restriction`错误。
- `only`、`except`、`prefix`、`rename`各自占一个解析步骤，内部导入集继续计数。
- 最外层`for`是阶段包装，本身不占导入集步骤；它包住的实际导入集照常计数。
  `for`仍只能出现在最外层，不能嵌套或藏在其它导入集内部。
- 同一库的重复导入仍消耗解析步骤，即使库已经完成加载，也不能绕过该限制。

因此，一个用户库声明加9999次直接导入可到达10000，下一次导入被拒绝。
1024个空库声明可以注册，第1025个被拒绝。两个阈值作用于同一个计数值，
不是互相独立的“1024次声明额度”和“10000次导入额度”；交互会话中先前的
导入也可能使后续声明更早触及声明阈值。这是冻结兼容政策，不能擅自改为独立额度。

Rust的`Realm`持有`ResolutionWork`，内部使用`Arc<AtomicUsize>`。
同一个解析环境的编译、宏展开和动态`environment`克隆共享计数器，
不会因为复制编译状态或丢弃一次失败结果而退还已经发生的工作。
递增采用饱和运算，不能因整数回绕重新获得额度。检查不调用用户代码，
`std`和`no_std + alloc`使用同一实现，不依赖线程局部变量或操作系统锁。

新的独立普通求值创建新的解析环境；持久交互会话及其派生动态环境继续共用
原解析环境的计数。宿主的累计`ResourceLimits.work_units`仍单独计费，
真实资源额度可能更早耗尽，不能把不可捕获的`resource`全部改成语言限制条件。

## 依赖深度与错误

同时正在解析的用户库依赖最多128层；第129层在进入库体前拒绝，分类为
`restriction`。循环依赖另行返回`library`错误；在固定深度已经耗尽时，
先报告固定深度限制。宿主主动配置的更小编译深度仍可提前触发资源拒绝。

固定限制与系统资源失败必须区分。前者属于实现可声明的语言限制，
动态`environment`路径可通过`implementation-restriction-violation?`捕获；
后者保持不可由Scheme处理器吞掉的`resource`。
取消检查在解析计数和宿主解析回调之前执行，取消不会额外调用解析器。

这次修订不重写版本约束求值、库初始化顺序或续延语义。
版本约束错误传播、全部深度和来源消息、低栈及全域OOM仍需各自证据，
不能用有限边界测试证明所有库输入均已通过。

## 验证方法

以下命令从本机转发至指定远端，不在本机执行编译或测试：

```sh
bash tools/remote.sh run python3 tools/run_library_limit_review.py \
  --expanded-budget --report docs/evidence/新的库边界批次.json
bash tools/remote.sh run python3 tools/run_update_regression.py \
  --suite unit --filter resolution_limit_tests \
  --report docs/evidence/新的解析计数批次.json
bash tools/remote.sh run python3 tools/run_update_regression.py \
  --suite unit --filter library_resolution_limits_recover \
  --report docs/evidence/新的同VM恢复批次.json
```

专项保存两端源码、完整命令、输出、返回值、错误码、工具摘要和冻结来源摘要。
高预算只用于让动态环境测试抵达固定解析边界，不改变生产默认预算。
动态循环只保留一个外层异常处理器，避免为每轮额外建立`guard`及续延快照，
以免夹具先耗尽资源而没有测到目标上限。

首轮夹具误用数字库名、声明数未计入预期，以及动态循环嵌套`guard`导致资源
先耗尽的原件均保留。修正后的真实差异与夹具错误分别登记，不能删除失败，
也不能把两端同报资源失败当作固定限制已一致。
