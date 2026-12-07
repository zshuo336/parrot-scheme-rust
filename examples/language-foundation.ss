#!r6rs
(define-syntax swap!
  (syntax-rules ()
    ((_ a b) (let ((temp a)) (set! a b) (set! b temp)))))
(define a 1)
(define b 2)
(define log '())
(define answer
  (call/cc
    (lambda (escape)
      (dynamic-wind
        (lambda () (set! log (cons 'in log)))
        (lambda () (escape 42))
        (lambda () (set! log (cons 'out log)))))))
(swap! a b)
(write (list a b))
(newline)
(write (list-sort < (map (lambda (n) (/ n 3)) '(3 1 2))))
(newline)
(write (list answer (reverse log)))
(newline)
(write (guard (c ((assertion-violation? c) 'caught)) (/ 1 0)))
(newline)
(values 1 2)
