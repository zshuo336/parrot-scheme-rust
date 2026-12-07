#!r6rs
(import (for (rnrs) run expand))

; R6RS 库报告 12.6 的 include，用文本端口读取 Scheme 表达式。
(define-syntax include
  (lambda (x)
    (define (read-file filename context)
      (call-with-port
        (open-file-input-port filename (file-options) (buffer-mode block) (native-transcoder))
        (lambda (port)
          (let loop ((datum (get-datum port)))
            (if (eof-object? datum)
                '()
                (cons (datum->syntax context datum) (loop (get-datum port))))))))
    (syntax-case x ()
      [(keyword filename)
       (with-syntax ([(expr ...) (read-file (syntax->datum #'filename) #'keyword)])
         #'(begin expr ...))])))

(write (let ()
         (include "flib.ss")
         (include "glib.ss")
         (f 5)))
(newline)
