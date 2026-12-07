(import (rnrs))

(define (bounds x y)
  (values (min x y) (max x y)))

(let-values (((low high) (bounds 9 3)))
  (write (list low high (- high low)))
  (newline))
