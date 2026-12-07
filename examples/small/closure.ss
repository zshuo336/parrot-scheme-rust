(import (rnrs))

(define (make-counter start)
  (let ((n start))
    (lambda (step)
      (set! n (+ n step))
      n)))

(let ((left (make-counter 10)) (right (make-counter 0)))
  (let* ((first (left 2)) (second (right 5)) (third (left 1)))
    (write (list first second third))
    (newline)))
