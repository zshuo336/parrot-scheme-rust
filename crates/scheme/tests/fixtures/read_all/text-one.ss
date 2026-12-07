(import (rnrs) (rnrs mutable-strings))
(define stage 0)
(define p
  (make-custom-textual-input-port "segment"
    (lambda (b s n)
      (case stage
        ((0) (string-set! b s #\A) (set! stage 1) 1)
        ((1) (set! stage 2) 0)
        (else (raise 'past-eof))))
    #f #f #f))
(let ((v (get-string-all p))) (if (eof-object? v) 'eof v))
