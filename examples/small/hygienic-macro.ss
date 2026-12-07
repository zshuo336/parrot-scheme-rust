(import (rnrs))

(define-syntax swap!
  (syntax-rules ()
    ((_ a b)
     (let ((temp a))
       (set! a b)
       (set! b temp)))))

(let ((temp 'original) (other 'new))
  (swap! temp other)
  (write (list temp other))
  (newline))
