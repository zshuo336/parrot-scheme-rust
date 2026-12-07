# 语言核心的分配入口与恢复验证

本次索引对应低内存修复 SDK，SHA-256 为 `af20790df1512be35b105fd4b6d2cc4135b815a8873a0fc396bca794ada21120`。远端从归档解包，使用固定 Rust 1.93.0，分别编译默认配置和关闭默认特性的语言核心。索引保留文件、行列、函数、调用目标、分类和配置。重复出现在两种配置的记录各自保留。[原始索引](evidence/allocation-inventory-20261203-r02-calls.jsonl.gz) · [候选身份、类别计数和 12 个定位检查](evidence/allocation-inventory-20261203-r02.json)

| 配置 | 有调用记录的文件 | 调用记录 | 装箱或共享对象 | 间接装箱 | 可失败预留或构造 | 容器增长候选 | 迭代器收集 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| std | 103 | 30,733 | 136 | 11 | 179 | 705 | 80 |
| no_std | 91 | 27,756 | 87 | 11 | 166 | 682 | 77 |

记录的单位是 MIR 中带核心源码位置、赋值结果和参数列表的调用。容器已有容量时，增长操作可以完全不申请；`clone` 的代价取决于值的实际类型。编译器生成的调用可能共享同一源码位置。原件保留“其他调用”，供继续追查包装函数、间接调用以及依赖内部的大整数和共享对象分配。该索引不能独立证明分配次数或错误恢复。

在指定远端项目根目录，可用下面的命令查看某个源文件对应的调用及准确位置。替换文件名或类别即可检查其他入口。

```sh
gzip -cd docs/evidence/allocation-inventory-20261203-r02-calls.jsonl.gz |
  jq -c 'select(.profile == "std" and (.file | endswith("/number.rs")) and .category == "装箱或共享对象") | {line,column,callee}'
```

## 已复核的位置

以下行号对应冻结的 SDK。开发树调整行号后仍可用函数名和索引中的源码摘要定位。

| 入口 | 失败可能影响的状态 | 同输入验证或下一项 |
| --- | --- | --- |
| `numeric.rs:110`，`collect_operands` | 部分转换的操作数及目标绑定 | 已发布 SDK 的三条变长路径分别在三次扩容边界拒绝分配，单次、持续拒绝与同 VM 重试已过。[包外报告](evidence/numeric-operands-20261203-r01-outside.json) |
| `numeric.rs:124`，`run_work` 中的暂停状态 | 当前原语是否能在出错后释放暂停状态，旧绑定能否保留 | 同一归档包外检查真实分配拒绝、GC 及再次执行。[包外报告](evidence/numeric-operands-20261203-r01-outside.json) |
| `complex.rs:1024`，`complex::call` | 两个固定参数被收集到可扩容向量，失败发生在结果写入前 | 旧版 256 字节拒绝使进程终止。开发版按原顺序取固定参数，定向测试核对该容量的请求消失。[旧版反例](evidence/complex-storage-20261203-r01-before.json) |
| `number.rs:629`，`Number::rectangular` | 首次装箱和结果经过 `bounded` 时的再次装箱，在 `set!` 完成前都可失败 | 旧版两次 128 字节申请各有单次及持续拒绝反例。开发版两配置均检查返回 Resource、原绑定、GC 和原 VM 重试。[源码复验证据](evidence/complex-storage-20261203-r01-fixed.json) |
| `number.rs:647`，`Number::negated`；`runtime_costs.rs:102`，`copy_number` | 复数复制或取负内部仍可能装箱，精确分量还会复制大整数 | 开放。为取负分派分别追踪输入复制和结果构造，按位置注入，确认旧对象、绑定和后续求值。 |
| `vm.rs:1190`，`Vm::register` | 冻结版先修改名称绑定再装箱和扩容，新增或替换回调时均可能终止 | 在写绑定前完成可失败装箱及表容量准备。双配置覆盖旧回调引用、新名称、绑定名称申请失败、释放次数及重试。名称所在 B 树节点的内部增长仍单独审查。[旧版 8 次终止](evidence/host-register-20261203-r01-before.json) · [同源回归](evidence/host-register-20261203-r01-full.json) |
| `vm.rs:2347`，未捕获条件的根与装箱 | 在生成异常期间再次申请失败，可能影响宿主根和错误类型 | 开放。追踪保留条件根、结果导出、异常返回及清理后的存活根。 |
| `pending.rs:160` 附近，`PendingToken::new` 的共享状态和两个回调 | 取消或关闭回调的所有权可能在构造中途转移 | 仅 std。开放。使用带资源的非零大小回调，核查失败时释放、关闭次数和后续操作。 |

## 当前源码的逐行对应

已对照旧 SDK 的 58,489 条 MIR 调用。4,717 条分配候选中，1,026 条直接复制无需分配，4 条有同版故障测试，3,687 条待核。另有 53,772 条其他调用保留追查。与当前源码比较，27 个文件变化、新增 1 个，1,000 条旧记录需重新定位。当前候选的 18 组专项、两份 JUnit、三套运行时对照及新版 SDK 索引仍待指定远端。

候选数量按配置和 MIR 调用分别计数。四条同版记录对应两个数值入口在两种配置下的测试。索引文件保留原始记录编号，可按编号回查原始函数和列号。直接复制的判定限于已核对的 Value 成员和标准库强引用复制；外层容器仍可能申请内存。对当前候选的故障恢复需另有执行报告。[逐行清单](evidence/allocation-reconciliation-20261203-r01-calls.jsonl.gz) · [源码摘要与分类计数](evidence/allocation-reconciliation-20261203-r01-summary.json)

后续源码已分别取得条件根和挂起令牌专项结果，环境绑定新增节点与会话关闭仍等待本轮远端测试。[条件根报告](evidence/condition-roots-20261203-r01-focused.json) · [原生库和挂起令牌报告](evidence/native-pending-20261203-r01-focused.json)

新 SDK 归档完成后，在指定远端用 `tools/audit_allocation_calls.py --batch <新批次> --sdk-report <该归档报告> --probes .runtime/allocation-reconciliation-20261203-r01/current-probes.json` 生成双配置索引。7 个定位检查覆盖两种配置，含 std 专有挂起钩子在 no_std 中的排除。旧版复现命令继续使用原定位检查。

## 复数复制与取负的定点验收

冻结归档的 72 项中有 42 次进程终止。开发树改用可失败装箱与原位取负，小分数和浮点复数 28/28 恢复，宽分数的四个大整数复制仍留下 16 次失败。隔离候选通过可失败的多字长复制，在两配置各 58 项中恢复并保留原绑定。正式源码接入见 T04-04.25，发行验收见 .26。[开发树原始结果](evidence/complex-copy-20261203-r01-after.json) · [候选结果](evidence/wide-exact-copy-20261203-r01.json) · [搬迁证据](evidence/wide-exact-copy-20261203-r01-relocation.json)
