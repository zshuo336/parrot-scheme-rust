(library (demo counter (1))
  (export next! snapshot &counter-limit counter-limit? counter-limit-value)
  (import (rnrs))
  (define-record-type counter (fields (mutable value)))
  (define-condition-type &counter-limit &error
    make-counter-limit counter-limit? (value counter-limit-value))
  (define current (make-counter 0))
  (define (next!)
    (if (= (counter-value current) 2)
        (raise (make-counter-limit 2))
        (begin
          (counter-value-set! current (+ (counter-value current) 1))
          (counter-value current))))
  (define-syntax snapshot
    (syntax-rules () ((_) (counter-value current)))))
