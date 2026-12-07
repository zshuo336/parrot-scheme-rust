(define (source length)
  (make-custom-binary-input-port "limit"
    (lambda (b s n)
      (let ((k (min length n))) (set! length (- length k)) k))
    #f #f #f))
(define size 1048576)
(define p (source (+ size 1)))
(define full-length (bytevector-length (get-bytevector-all (source size))))
(define overflow
  (guard (c ((implementation-restriction-violation? c) 'limit)) (get-bytevector-all p)))
(let* ((extra (get-u8 p)) (end (get-u8 p)))
  (list full-length overflow extra (eof-object? end)))
