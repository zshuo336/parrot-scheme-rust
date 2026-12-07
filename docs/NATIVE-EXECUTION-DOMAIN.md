# 原生回调与显式执行域

## 合同与适用范围

原生回调持有受限的`NativeContext`，可以导入、导出及返回Root，可以请求取消或
预留工作和分配额度。回调不能递归执行Scheme。`std`保留线程局部入口检查；
当前主源新增`NativeExecutionDomain`，供`no_std + alloc`的宿主显式绑定同一串行
调度域中的VM。域是共享身份，不是全局标志、线程编号或调度器。

候选四配置36次、双配置Clippy及std2506/no_std2058完整预检通过后，仅合并五文件。
当前主源迁移、差分与24工程重新执行；合并不等同已经正式发布。

```rust
use parrot_scheme_rust::{LibrarySet, Limits, NativeExecutionDomain, Vm};

let domain = NativeExecutionDomain::new();
let first = Vm::with_native_domain(
    Limits::default(), LibrarySet::default(), domain.clone(),
)?;
let second = Vm::with_native_domain(
    Limits::default(), LibrarySet::default(), domain.clone(),
)?;
```

同一宿主调度线程、Actor循环或无OS主循环中的VM应使用同一域。独立并发调度线程
使用独立域；跨线程转移VM时，宿主需要保留或重新规划其所属调度域。绑定关系在
构造时固定，没有运行期替换接口。域不承担整个VM执行期间的互斥，宿主仍需遵守
VM独占和串行调度合同，不能用此对象代替Mutex或实时调度器。

## 进入、拒绝与释放

进入`NativeFunction`同步或异步回调时，边界用原子compare_exchange取得域内的
回调活动标志；失败返回State。回调活动期间，域内VM的构造、提交、预览、宿主
过程调用和分片入口都先检查域，再进行参数检查或修改执行状态。拒绝分片不会
消耗指令、产生输出、取消或完成预先启动的另一个VM。回调结束后，该VM可以继续。

边界持有域身份并在Drop中释放。普通成功、回调错误、取消及`std`可捕获panic
都释放标志。无OS的panic=abort、OOM终止或断电不能靠Drop恢复；它们属于宿主
设备故障策略。异步返回Pending之后回调已结束，等待和完成仍遵守既有所有权及
操作身份合同，不能长期占用这个回调标志。

`std`仍先检查当前线程的原生回调状态，因而在同一线程创建一个新域也不能绕过
JVM兼容的重入限制。`no_std`没有可移植TLS，不能自动识别另行创建且未绑定的VM；
宿主必须向同一调度域中的所有VM传入相同对象。这个前提在公开接口中明确，不能
宣称能隔离任意恶意宿主Rust代码。`Vm::register`旧datum回调不是NativeFunction，
仍按旧接口合同使用；不把本次修复扩展为所有宿主trait回调的统一边界。

## 编译与宏展开

外层VM把域复制到Expansion；创建或复用展开VM时继续传递同一身份。运行期
`environment`和`eval`沿用原Expansion，嵌套transformer也继承域。域只在宿主回调
期间活动，不会阻止语言实现内部合法的宏展开或动态eval。没有增加标准Scheme
语法或改变标准程序的库导入与阶段语义。

独立CompilationInspector不持有用户NativeLibrary，其内部VM沿既有编译合同运行。
本次不增加全局默认域，不使用单个全局busy误拒绝独立调度线程。

## 证据与剩余验收

旧主源已在debug/release真实复现：NativeFunction内对预先启动第二VM调用
`run_slice`，能够执行并输出`inner`。每配置四项测试三失败，跨线程独立执行正常。
独立入口保护八次专项和std2498/no_std2052全套成功。显式域首轮私有字段初始化
编译失败保留，修正后r02四配置36次通过。

完整域候选预检已通过，当前迁移与差分、24工程、嵌入式交叉目标和影响平台尚需收齐；
全域OOM、任意宿主回调无限阻塞及真机时延不由这些测试证明。报告全部使用新批次，
旧错误和未合并状态可追溯，不将局部专项自动晋级为整个宿主任务完成。
