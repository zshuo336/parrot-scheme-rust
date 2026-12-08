#!r6rs
(import (rnrs) (party) (let-div))

(define p (make-party))
(pop! p)
(push! p (push (make 5 5) 1))
(pop! p)

;; 商和余数都绑定到调用方指定的变量，外层的同名变量保持原值。
(let ((q 'outer) (r 'outer))
  (write (list (let-div 14 5 (q r) (list q r))
               (let-div -14 5 (q r) (list q r))
               q r))
  (newline))
