# 当前语言使用与兼容边界

本实现以 R6RS 和冻结的 parrot-scheme-jvm 标准语言行为为合同。本文提供当前实现的使用入口，完整导出清单见 compat/java-baseline.json，逐断言状态和剩余边界见 PROGRESS.md、PLAN.md 与 TESTING.md。基线测试通过不等于任意 R6RS 程序都已被证明兼容。

## 求值和值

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

内部定义必须出现在过程体表达式之前，并以最终表达式结束。实现与 Java 一样拒绝重复局部绑定，包括内部定义与同一过程形参重名。宏引入定义、定义拼接和前向绑定参与统一定义上下文检查。

固定参数、点尾参数和仅 rest 参数都可用：

```scheme
((lambda (x . rest) rest) 1 2 3) ; (2 3)
((lambda args args) 1 2)         ; (1 2)
```

## 控制流

支持 if/begin/and/or/when/unless/cond/case/do/assert。and/or 返回被选中的原始值，未选择的分支不求值。cond 支持 test-only 和 =>；case 的 key 只计算一次，用 eqv? 匹配 datum。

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

字符串以 Unicode scalar 索引，补充平面字符不是两个 UTF-16 code unit。list? 对循环列表返回假，equal? 使用已访问对象对比较循环结构。标准 write_value 拒绝循环数据并报 assertion，与基线合同一致；内部调试预览可以显示 #<cycle>，该标记不属于可再次读取的序列化协议。

## 输出、错误与宿主

display/write/newline/write-char 支持标准端口签名。已实现文本/二进制内存端口、六类回调端口、文件端口、UTF-8/16/32 转码、lookahead、位置、关闭和 flush。标准流经 HostIo、文件经 FileSystem/FileHandle 显式注入；未配置文件能力不会自动访问操作系统。

Evaluation.output 是显式输出，Evaluation.values 是每个最终值的 write 表示，objects 保存 Root，两者与输出独立。exit 返回宿主退出状态，不终止嵌入进程；CLI 将其转换为进程退出码。

Rust Error 提供错误种类、消息、源码跨度、条件对象、cause 和 suppressed 清理故障。普通语言异常可由 Scheme handler 恢复；取消、资源不足与 fatal 宿主故障不能被 guard 吞掉。错误不回滚已发生的状态修改和输出；captured_output() 可以取得错误前输出。

Vm::register 只注册当前 VM 的能力，其他 VM 不自动获得该过程。datum 支持数字、字符、字符串、符号、列表、向量和字节向量；过程和循环结构通过 Root 保留身份。Root 只能交回原 VM，存活句柄参与 GC 根追踪。NativeLibrary/NativeContext 提供版本、参数合同和类型化 HostReference，HostType 按令牌身份匹配。std 配置另提供 PendingToken、Engine/Fiber、交互会话、SchemeExecutor 和调试器；no_std 使用同步 VM 与显式分片，仍需 alloc。

## 宏、库与其他标准库

导入支持版本约束及 only/except/prefix/rename/for，自定义 library 使用 export 隔离和精确整数 phase。宿主先通过 add_library_source 或具名来源接口注入库，再执行导入程序。environment/eval 遵守导出和阶段身份，不隐式取得所有过程。

卫生宏包括 define-syntax、let-syntax、letrec-syntax、syntax-rules、syntax-case、with-syntax、identifier-syntax、变量 transformer 和 quasisyntax。语法对象支持 datum->syntax、syntax->datum、标识符绑定比较、generate-temporaries 和 syntax-violation。展开 VM 可受控重入 eval，但不能遗留异步操作；拒绝后应清理操作而不取消外层求值。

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
