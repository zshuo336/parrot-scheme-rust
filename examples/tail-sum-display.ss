; Explicit-frame tail recursion: no Scheme calls use the Java call stack.
(define (sum n total)
  (if (= n 0)
      total
      (sum (- n 1) (+ total n))))
(sum 100000 0)
; Hello World
(display "Hello World\n")
(display (sum 100000 0))
(newline)
(exit)

