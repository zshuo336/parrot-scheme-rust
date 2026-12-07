(import (rnrs) (rnrs mutable-strings))

(define (custom text)
  (let ((i 0))
    (make-custom-textual-input-port "cursor"
      (lambda (buf start count)
        (if (or (= i (string-length text)) (= count 0)) 0
            (begin (string-set! buf start (string-ref text i))
                   (set! i (+ 1 i))
                   1))) #f #f #f)))

(define (inspect open text)
  (let* ((p (open (string-append "prior" "\n" text)))
         (prior (get-datum p))
         (caught (guard (c (else (list (lexical-violation? c)
                                       (i/o-read-error? c)
                                       (eq? p (i/o-error-port c))
                                       (condition-message c))))
                   (get-datum p))))
    (write (list caught (get-char p)))
    (newline)))
(for-each (lambda (open)
  (for-each (lambda (text) (inspect open text))
            '("\\xDDDD;Z" "\r\n  \\xDDDD;Z" ")Z" "\"unterminated"
              "a\\qZ" "a\\" "a\\x42" "#wat Z" "#\\unknown Z" "([a)Z"
              "(a . x y)Z" "(a .)Z" "(. x)Z" "#(a . b)Z" "#vu8(256)Z" "(a")))
  (list open-string-input-port custom))
