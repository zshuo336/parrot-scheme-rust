# 显式标准库配置与端侧驻留裁剪

`Vm::new`和`Vm::default`继续加载完整标准库，作为与修正版JVM的默认兼容入口。
端侧宿主可在创建VM时选择库集合，选择在该VM生命周期内固定，不能在脚本中扩充。

```rust
use parrot_scheme_rust::{LibrarySet, Limits, Vm};

let libraries = LibrarySet::only(&["lists", "arithmetic fixnums"])?;
let mut vm = Vm::with_libraries(Limits::default(), libraries)?;
let result = vm.eval("(fold-left + 0 '(19 23))")?;
assert_eq!(result.values, ["42"]);
```

库名是`rnrs`之后的规范后缀，例如`base`、`lists`、`io ports`、`io simple`、
`records syntactic`、`records procedural`、`syntax-case`和`arithmetic flonums`。
`LibrarySet::default().names()`列出全部可选项。未知名称在创建配置时返回Library错误；
重复名称去重，`base`总是保留。`only(&[])`是基础库配置，仍包含完整精确数值塔和基础控制。

程序可显式导入所选库，标准版本匹配及only/except/prefix/rename/for等导入组合沿用
同一解析器。禁用库即使仅导入一个符号或通过用户库重导出也会失败。`(rnrs)`复合库
只有组成它的全部库都启用时才可导入，不把部分集合冒充完整`(rnrs)`。
未显式import的程序仍支持原有顶层定义和同名重绑定；它只能取得配置已提供的标准值与语法。
用户自定义过程可以使用禁用库中的同名符号，这不等于重新开启标准库。

运行时`environment`、R5RS环境、交互编译及过程式宏的展开VM沿用创建者的库配置。
编译器合成记录构造器使用所需私有实现，但不会因此给用户导出禁用的procedural库。

`std`宿主通过`Engine::with_libraries(config, libraries)`将同一配置用于Fiber及交互会话；
通过`SchemeExecutor::with_libraries(config, libraries, capacity, parallelism, slice)`
在独占执行线程创建相同配置的VM。原EngineConfig字段和原构造器不变，原构造器默认完整库。

## 首轮内存量化

2026-11-25，完整/基础配置、std/no_std各三个独立64位Linux进程均完成初始化、求值42、
GC及销毁。std完整启动活跃请求1910060字节，基础304474字节；启动峰值4393566降至
597108字节，约降低86.4%。求值后GC活跃请求1661540降至163241字节，启动申请次数
498823降至65885。no_std相应峰值4393286降至596828字节，求值后1661332降至163033字节。
所有VM销毁增量均0，std另有56字节线程基线。这是首轮API候选的固定报告，不自动覆盖
后续Engine/Executor入口增量，最终同源复验另立批次。

最终同源r02四组内存复验取得相同数值。库配置专项r03实际76次通过：std19项集成及
1项全库导出、no_std17项集成及1项全库导出，各执行debug/release，不能把76次当成76种语义。
Cortex-M7额外启用`base-profile`：链接脚本把堆严格限定为1MiB，不启用片内扩展堆，
十项基础程序全部执行，峰值请求322260字节、VM销毁增量0；栈观察28944字节、保护区完整。
这里另保留1MiB栈及代码/静态数据，不能声称总共只需1MiB RAM，更不替代完整库全部共享程序。

默认完整候选已完成六阶段4236原迁移登记点、1069双VM共享差分、23工程、实际框架8项
以及完整MCU的18基础加1069共享共1087项，全部来源不变。标准403义务、748声明及36项
既有发现的追踪核对通过，十组摘要变化的专项已真实重放。两配置各12000轮基础库宏编译
替换和GC保持受管对象61到61、代码函数26到26，旧子闭包与列表均保活。
ARM64最终5308/5308通过：std2262、no_std1974、共享1069、分配失败3，来源不变。
这属于库配置候选；后续数值预算修改另行回归，不能继承本候选的源码身份。

## 裁剪机制

标准导出清单是配置的唯一库目录。初始化先解析受信bootstrap源码，建立顶层定义表，
以所选库的导出为根递归收集定义依赖，只编译保留的定义。符号扫描采用保守依赖：
局部变量或引用数据与定义同名也可能保留额外实现，但不会因此删除必要依赖。
端口原语按名称调用私有Scheme辅助过程，这类边额外加入保留根，避免只扫描源码漏掉它们。
初始化结束后移除非必需标准环境绑定，GC回收已失根对象与代码。用户全局只发布所选导出。

这首先缩减运行时驻留函数、指令和对象，并降低编译bootstrap的临时工作。
完整Reader、编译器、Unicode表、数值实现及受信bootstrap文本仍在映像中；当前没有通过
Cargo feature删除相应机器码，也不声称已适配几十KiB RAM的MCU。
库配置不是安全沙箱：宿主注入的原生能力、文件系统、I/O及资源限额仍需单独配置。

## 验收

四配置验证std/no_std乘debug/release，覆盖默认VM行为对照、全部库逐值导出、私有依赖、
记录语法、流式端口、宏、动态环境、禁用导入与失败后恢复。以实际allocator统计比较
相同候选的完整/基础配置，各三个独立进程，分别记录初始化活跃字节、峰值、次数和销毁。
不以受管堆估算替代真实allocator观察，也不把64位主机数字当32位MCU最低容量。

所有命令仅经指定远端执行：

```sh
bash tools/remote.sh run python3 tools/run_library_profile_review.py \
  --report docs/evidence/新的库配置测试.json
bash tools/remote.sh run python3 tools/run_startup_memory_review.py --base-only \
  --report docs/evidence/新的基础库内存.json
bash tools/remote.sh run python3 tools/run_startup_memory_review.py --no-default-features \
  --base-only --report docs/evidence/新的无std基础库内存.json
```

默认完整配置还须执行全部原JVM测试迁移、标准共享差分和完整工程门禁。现有历史通过
不会自动继承给这次语言实现修改。T04-02整体状态以TASKS与PROJECT_TODO的验收记录为准。
