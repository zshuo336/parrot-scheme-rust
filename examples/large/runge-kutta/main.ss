#!r6rs
(import (rnrs base) (rnrs io simple) (runge-kutta))

(define (damped-oscillator r l c)
  (lambda (state)
    (let ((voltage (vector-ref state 0))
          (current (vector-ref state 1)))
      (vector (- (+ (/ voltage (* r c)) (/ current c))) (/ voltage l)))))

(let loop ((states (integrate-system (damped-oscillator 10000 1000 .001)
                                    '#(1 0) .01))
           (remaining 4))
  (write (head states))
  (newline)
  (if (= remaining 1)
      (close-output-port (current-output-port))
      (loop (tail states) (- remaining 1))))
