#!r6rs
(library (runge-kutta)
  (export integrate-system head tail)
  (import (rnrs base))

  (define head car)
  (define (tail states) ((cdr states)))

  (define (scaled scale vector)
    (vector-map (lambda (x) (* scale x)) vector))

  (define (runge-kutta-4 derivative h)
    (lambda (y)
      (let* ((k0 (scaled h (derivative y)))
             (k1 (scaled h (derivative (vector-map + y (scaled 1/2 k0)))))
             (k2 (scaled h (derivative (vector-map + y (scaled 1/2 k1)))))
             (k3 (scaled h (derivative (vector-map + y k2)))))
        (vector-map + y (scaled 1/6 (vector-map + k0 (scaled 2 k1)
                                                (scaled 2 k2) k3))))))

  (define (integrate-system derivative initial-state step)
    (let ((advance (runge-kutta-4 derivative step)))
      (let next ((y initial-state))
        (cons y (lambda () (next (advance y))))))))
