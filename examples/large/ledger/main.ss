(import (rnrs) (rnrs programs) (demo ledger))

(let ((args (cdr (command-line))))
  (when (> (length args) 1)
    (assertion-violation 'ledger "用法：main.ss [输入文件]"))
  (write (call-with-input-file (if (null? args) "entries.dat" (car args)) reconcile))
  (newline))
