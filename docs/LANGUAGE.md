# 当前语言使用与兼容边界

标准库默认完整。端侧宿主可用`LibrarySet::only`及`Vm::with_libraries`在创建时指定
库集合，基础库恒保留；Engine、交互和Executor也可使用同一配置。所选标准库内的程序
沿用原语义，禁用库导入会失败，宏VM和eval不能重新打开禁用库。配置用于驻留裁剪，
不是安全沙箱或机器码链接裁剪。完整Rust示例、名称和验收见[库配置](LIBRARY-PROFILES.md)。

本实现以 R6RS 和指定 JVM 工作区的标准语言行为为合同。当前上游为 `../languages/parrot-scheme-jvm`。每次对照使用的提交和完整源码归档可从[JVM 来源配置](../compat/current-jvm-source.json)追溯。748 条标准声明、中文语义及关联示例见[标准语义清单](reference/R6RS-RUST-TRACEABILITY.md)。宿主接口见[API 合同](HOST-API-CONTRACT.md)。

## 字节向量整数字段

字段宽度须为正整数。空列表与空字节向量可以用任意正宽度相互转换。读取整数字段时先校验范围，再剥离高位的零或负数的符号扩展字节。默认配置接受 −2^65536 到 2^65536−1。写入时先检查工作预算，再改动目标字节。两种端序的 8193 字节示例见[端侧验收](progress/evidence/jvm-bytewidth-67462ce-r01-targets/report.json)。

## Unicode 15.1 的字符折叠

`char-foldcase` 返回一个字符，使用 Unicode 15.1 的默认简单折叠。`char-ci<?` 等过程比较折叠后的码点。例如 `(char->integer (char-foldcase #\xAB70))` 返回 5024（U+13A0），`(char-ci<? #\xAB70 #\x3000)` 返回 `#t`。先对 U+AB70 调用 `char-upcase`，再调用 `char-downcase`，结果是 U+AB70。

R6RS 库报告第 1.1 节还用先大写后小写描述字符折叠，并单列土耳其语的 U+0130 和 U+0131。按本版 Unicode 数据，排除这两个字符，仍有 175 个标量的两种运算结果不同。远端枚举了全部 1,112,064 个标量，然后在 JVM 和 Rust 的公开 Scheme 入口逐项验证 175 个差异标量和两个特例。[标准文本](https://www.r6rs.org/final/html/r6rs-lib/r6rs-lib-Z-H-2.html#node_sec_1.1) · [Unicode 数据](https://www.unicode.org/Public/15.1.0/ucd/CaseFolding.txt) · [双端结果](progress/evidence/jvm-unicode-manual-63d8808-r01-manual/report.json)

## 确定性数学参考

远端先验证当前上游原版，再在独立源码副本中生成确定性数学参考。当前修订涉及 `NumericLibrary.java` 和 `ComplexNumbers.java`，补丁路径及修改前后的文件摘要见[数学参考配置](../compat/current-jvm-math.json)。2026-11-24 的 assert 与数学合并补丁留作旧快照复现。
普通实数`exp/sin/cos`对齐JVM的StrictMath确定性行为，避免默认Math硬件内建随平台改变末位。
Rust使用对应无OS内核；复数`exp`对有限大实部按分量恢复指数，避免中间半径溢出。

例如`(assert 42)`返回42且表达式只求值一次；`(exp 1.0)`的binary64位模式为
`0x4005bf0a8b14576a`；`(exp 710.0+0.7853981633974483i)`的实虚分量均有限。
这些位模式是项目兼容政策，不是R6RS对全部实现的统一舍入要求。NaN比较类别而不固定payload，
有符号零按已定义入口保留。原失败及旧位预期保留在证据中；具体测试范围见TESTING.md，有限
验证不构成所有输入正确舍入证明。

## 求值和值

主程序及每个用户库分别允许最多 4,096 次宏调用。例如，库内用了 4,096 次宏后，导入它的程序仍可使用自己的宏。同一编译单元的第 4,097 次展开产生 `restriction`。宿主设置的累计工作量与分配配额覆盖整个执行过程，包括传递导入和常量准引用折叠。[双端边界用例](evidence/jvm-languages-8f58368-r11-final.json)

只有 `#f` 是假，空列表 `()` 为真。过程调用的 operator 和 operands 当前按从左到右求值，遵循现有 Java 合同。R6RS 本身没有要求所有实参都按这一固定顺序，跨实现一致性仍要求这里使用同一顺序。

程序的最后一个表达式决定返回值束。`define/set!/display` 等可返回未指定值；宿主结果和 CLI 不打印未指定值。`(values)` 可以返回零个值，`(values 1 2)` 返回两个值。单值上下文收到零个或多个值会报 values；过程实参数量不匹配报 arity。

```scheme
(if '() 1 2)                           ; 1
(call-with-values (lambda () (values 1 2)) +) ; 3
(let-values (((a b) (values 20 22))) (+ a b)) ; 42
```

## 数字与外部表示

整数和有理数保持精确，不以 i64 截断；小数和带指数的十进制默认非精确；`#e` 要求精确，`#i` 要求非精确。支持二、八、十、十六进制前缀，精确/非精确复数、矩形/极坐标及精度标记；fixnums、flonums、bitwise、初等函数和特殊数值条件均已有实现与边界测试。

```scheme
(+ 9223372036854775807 1)  ; 9223372036854775808
(+ 1/3 1/6)               ; 1/2
#e1.25                     ; 5/4
#xfeed                     ; 65261
(< 9007199254740992.0 9007199254740993) ; #t
```

精确除零与 Java 一样报 numeric。默认数字位数上限是资源策略，不是数字类型位宽。非精确数支持无穷、NaN 和带符号的零；复数函数保留主值分支。浮点打印已实现 Java 显示兼容，完整差分按可观察文本比较，不用容差隐藏差异。pending/java11-float-shortest 是保留历史名称的回归用例，当前通过。

Reader 支持 `()`、`[]`、点尾、quote 缩写、`#(...)`、`#vu8(...)`、`#\x1f600`、字符串转义、行注释、嵌套 `#|...|#` 和 `#; datum`。quasiquote、syntax 和 quasisyntax 可执行，包含嵌套层级与插入检查。Unicode 分类、大小写和规范化使用与基线对齐的固定 15.1 数据。

DatumReader 按 datum 返回嵌套位置树及完整源码身份；StreamDatumReader 通过 peek/take 输入，无需等到 EOF 才返回完成的 datum。流输入不附加完整内容摘要，累计缓冲和性能限制见 ARCHITECTURE.md。

### 欧几里得除法和平衡除法

对于精确实数 `x` 和非零精确实数 `y`，`(div-and-mod x y)` 返回商和余数两个值，满足 `x = q*y + r` 和 `0 <= r < |y|`。`div`、`mod` 分别取这两个值。`div0-and-mod0` 使用平衡区间 `-|y|/2 <= r < |y|/2`，对应的单值过程是 `div0` 和 `mod0`。恰好落在半数边界时，平衡余数取负。

```scheme
(call-with-values (lambda () (div-and-mod -7 4)) list)   ; (-2 1)
(call-with-values (lambda () (div0-and-mod0 6 4)) list)  ; (2 -2)
(mod 7/3 1/2)                                           ; 1/3
```

宿主配置的精确数位数上限分别作用于调用者要取得的值。例如 `mod` 可以在商超限时返回可表示的余数。双值调用要求商和余数均可表示，任一值超限都会引发可由 `implementation-restriction-violation?` 识别的条件。宿主对工作量和中间存储的预算仍然生效。[跨 VM 边界程序](../compat/exact-division-cases.json)

## 绑定与闭包

```scheme
(define (counter n)
  (lambda () (set! n (+ n 1)) n))
(define next (counter 40))
(next) ; 41
(next) ; 42
```

`let` 的初值在外层作用域计算，`let*` 依次进入新作用域并允许遮蔽。`letrec` 和 `letrec*` 先为递归变量建立未初始化单元，分别同时或依次初始化。读取或修改尚未初始化的单元会报 `uninitialized`。

```scheme
(letrec* ((x 3) (y (+ x 1))) y) ; 4
(letrec* ((x y) (y 3)) x)       ; uninitialized
```

内部定义必须出现在过程体表达式之前，并以最终表达式结束。实现与当前 Java 一样把形参区与内部定义区分为嵌套作用域，允许内部定义遮蔽形参；同一个定义区中的重复定义仍被拒绝。宏引入定义、定义拼接和前向绑定参与统一定义上下文检查。

```scheme
((lambda (x) (define x 42) x) 1) ; 42
```

固定参数、点尾参数和仅 rest 参数都可用：

```scheme
((lambda (x . rest) rest) 1 2 3) ; (2 3)
((lambda args args) 1 2)         ; (1 2)
```

## 控制流

支持 if/begin/and/or/when/unless/cond/case/do/assert。and/or 返回被选中的原始值，未选择的分支不求值。cond 支持 test-only 和 =>；case 的 key 只计算一次，用 eqv? 匹配 datum。

`assert`只求表达式一次：真值返回原对象，只有`#f`触发含`&assertion`和`&message`的异常，irritant保留原表达式。该规则修正了旧JVM及Rust返回未指定值的共同缺陷，JVM修复以独立补丁交付；不能用旧冻结版本验证此新行为。

```scheme
(cond ((+ 1 2) => (lambda (n) (+ n 39))) (else 0)) ; 42
(case 2 ((1 3) 'odd) ((2 4) 'even) (else 'other)) ; even
(define f
  (case-lambda
    (() 0)
    ((x) x)
    ((x . rest) (+ x (length rest)))))
(f 40 1 2) ; 42
```

proper tail calls 由 VM 实现，不消耗无界 Rust 调用栈。`apply` 的尾转移也保持有界帧。

```scheme
(let loop ((n 100000) (sum 0))
  (if (= n 0) sum (loop (- n 1) (+ sum n))))
```

call/cc 和 call-with-current-continuation 可用于非局部退出和多次恢复；续延共享捕获环境中的变量单元。dynamic-wind、handler 链和续延共用动态上下文，离开的 after 与进入的 before 按顺序执行。raise、raise-continuable、with-exception-handler、guard、标准条件层次及复合条件均已有实现。

```scheme
(+ 1 (call/cc (lambda (escape) (escape 41)))) ; 42
```

## 可变数据

`cons/list/vector/make-vector/make-string/string-copy/make-bytevector` 构造可变对象。引号列表、字符串字面量、向量字面量和字节向量字面量不可变。

```scheme
(let ((p (cons 1 2))) (set-car! p 42) (car p)) ; 42
(set-car! '(1 2) 3) ; assertion
(let ((s (string-copy "ab")))
  (string-set! s 1 #\x)
  s) ; "ax"
```

字符串按 Unicode 标量索引，每个补充平面字符占一个位置。`list?` 对循环列表返回假。`equal?` 比较循环结构的无限展开。例如，两个环中的元素都是符号 `entry` 时，即使周期不同，它们也相等。用 `set-car!` 修改其中一个环的元素，下一次比较会观察到变化。以 `equal-hash` 与 `equal?` 创建的哈希表也能使用结构相等的另一个环查询。标准写出器遇到循环数据会报 `assertion`，内部调试预览以 `#<cycle>` 标示回边。[可运行示例](../crates/scheme/tests/fixtures/equality/different-periods.ss)

## 输出、错误与宿主

display/write/newline/write-char 支持标准端口签名。已实现文本/二进制内存端口、六类回调端口、文件端口、UTF-8/16/32 转码、lookahead、位置、关闭和 flush。标准流经 HostIo，文件经 FileSystem/FileHandle 适配；`std` 默认提供 OsFileSystem，`no_std` 默认无文件系统。需要限制文件能力的嵌入宿主应明确替换或移除默认适配器，不能假定 `std` VM 默认隔离文件访问。

Evaluation.output 是显式输出，Evaluation.values 是每个最终值的 write 表示，objects 保存 Root，两者与输出独立。`(exit)` 终止当前求值，宿主可以继续运行下一个程序。省略参数返回状态 0，`#f` 返回 1。精确整数按低 32 位解释为有符号宿主状态，其余对象返回 0。Linux shell 观察到状态的低 8 位。例如 `(exit (- (+ (expt 2 80) 7)))` 的宿主状态是 −7，shell 状态是 249。

Rust Error 提供错误种类、消息、源码跨度、条件对象、cause 和 suppressed 清理故障。普通语言异常可由 Scheme handler 恢复；取消、资源不足与 fatal 宿主故障不能被 guard 吞掉。错误不回滚已发生的状态修改和输出；captured_output() 可以取得错误前输出。

`assert` 在条件为真时返回该表达式的原值，且只求值一次；例如 `(assert 42)` 返回 `42`。条件为 `#f` 时抛出断言条件。JVM 冻结版本的旧行为和修正版分别保留证据，修正通过独立补丁提供。

`&no-infinities` 和 `&no-nans` 均为 `&implementation-restriction` 的无新增字段子类型。对应构造器使用 `(make-no-infinities-violation)` 和 `(make-no-nans-violation)`，不接收参数。R6RS 官方页面的过程标题带有 `obj`，但同节 `define-condition-type` 定义没有字段；本实现和 JVM 按后者采用零参数，冻结规范摘录保留原文及此差异说明。这两个条件类型不表示本实现禁止无穷和 NaN，当前 binary64 支持二者。

Vm::register 只注册当前 VM 的能力，其他 VM 不自动获得该过程。datum 支持数字、字符、字符串、符号、列表、向量和字节向量；过程和循环结构通过 Root 保留身份。Root 只能交回原 VM，存活句柄参与 GC 根追踪。NativeLibrary/NativeContext 提供版本、参数合同和类型化 HostReference，HostType 按令牌身份匹配。std 配置另提供 PendingToken、Engine/Fiber、交互会话、SchemeExecutor 和调试器；no_std 使用同步 VM 与显式分片，仍需 alloc。

`std`的`NativeFunction`回调边界利用线程局部状态拒绝递归进入Scheme，包括驱动
预先启动的另一个VM。`std/no_std`还可用`NativeExecutionDomain`显式绑定同一串行
调度域中的VM，`Vm::with_native_domain`在构造时接受共享域；回调期间拒绝域内
提交、预览和分片，宏及动态eval继承域。`no_std`不自动识别另行创建且未绑定的VM，
宿主必须传递相同域对象。独立线程使用独立域，域不代替VM独占或调度锁。详见
[原生执行域合同](NATIVE-EXECUTION-DOMAIN.md)。

## 宏、库与其他标准库

导入支持版本约束及 only/except/prefix/rename/for，自定义 library 使用 export 隔离和精确整数 phase。宿主先通过 add_library_source 或具名来源接口注入库，再执行导入程序。environment/eval 遵守导出和阶段身份，不隐式取得所有过程。

卫生宏包括 define-syntax、let-syntax、letrec-syntax、syntax-rules、syntax-case、with-syntax、identifier-syntax、变量 transformer 和 quasisyntax。语法对象支持 datum->syntax、syntax->datum、标识符绑定比较、generate-temporaries 和 syntax-violation。展开 VM 可受控重入 eval，但不能遗留异步操作；拒绝后应清理操作而不取消外层求值。

与固定JVM参考一致，`let-syntax`、`letrec-syntax`每个绑定列表最多128项，先检查
列表长度，再检查绑定元素；超限为实现限制错误。Transformer每次结果转换最多
100000节点、128层深度，连续两次展开分别计算这个固定限额；来源复制另有每次
100000节点限额。跨阶段累计工作/分配预算仍持续收费，不因宏调用结束而清零。
展开VM返回后的字符串、数值、字节向量及包装语法复制也在复制前检查预算；资源
耗尽和取消保留原错误类别，不能改写成普通语法错误。这些数值是实现资源政策，
不意味着R6RS标准要求所有实现使用相同上限。

`generate-temporaries`保证生成新鲜标识符及卫生绑定，具体名字拼写不是可移植合同。
冻结JVM使用每次随机UUID，Rust使用执行域内唯一名字；应比较绑定、重复引用及新鲜性，
不能依赖某次`syntax->datum`之后的临时符号文本。宏检查器保留这种身份关系，普通
用户标识符和展开文本仍按具体内容比较，不把所有名字统一替换后假装行为相同。

```scheme
(import (rnrs))
(define-syntax swap!
  (syntax-rules ()
    ((_ a b)
     (let ((temporary a)) (set! a b) (set! b temporary)))))
(let ((temporary 99) (x 1) (y 2))
  (swap! x y)
  (list x y temporary)) ; (2 1 99)
```

records/conditions 支持程序式和语法式定义、继承及 protocol；sorting 保持稳定，hashtables 支持自定义 hash/equivalence，枚举与 r5rs delay/force 已有实现。容器和端口回调在原 VM 执行，保持续延、异常与 GC 根。

未证明的范围包括规范全域覆盖、所有平台浮点组合、每种分配失败恢复、长期不可达代码回收、硬实时、真实 Parrot 集成及 MCU/RK3576 板级运行。当前源码不包含 Android 或其他业务扩展。
