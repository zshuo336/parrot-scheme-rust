(import (rnrs) (rnrs mutable-strings))
(define stage 0)
(define p
  (make-custom-binary-input-port "segment"
    (lambda (b s n)
      (case stage
        ((0) (bytevector-u8-set! b s 65) (set! stage 1) 1)
        ((1) (set! stage 2) 0)
        (else (raise 'past-eof))))
    #f #f #f))
(let ((v (get-bytevector-all p))) (if (eof-object? v) 'eof v))
