(define effects 0)

(define (add-one n)
  (set! effects (+ effects 1))
  (+ n 1))

(define (make-adder captured)
  (lambda (n) (+ captured n)))

(define add-ten (make-adder 10))
