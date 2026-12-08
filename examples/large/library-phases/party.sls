#!r6rs
(library (party)
  ;; 重新导出的五个绑定
  ;; make, push, push!, make-party, pop!
  (export (rename (balloon:make make)
                  (balloon:push push))
          push!
          make-party
          (rename (party-pop! pop!)))
  (import (rnrs)
          (only (stack) make push! pop!) ; 仅引入所需的栈操作
          (prefix (balloons) balloon:))
  ;; 用栈保存气球，初始放入两个气球。

  (define (make-party)
    (let ([s (make)]) ; 栈库的 make
      (push! s (balloon:make 10 10))
      (push! s (balloon:make 12 9))
      s))
  (define (party-pop! p)
    (balloon:pop (pop! p))))
