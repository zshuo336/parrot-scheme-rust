(library (demo entry)
  (export parse-entry entry-id entry-account entry-amount bad-entry? bad-entry-reason reject)
  (import (rnrs))

  (define-record-type entry (fields id account amount))
  (define-condition-type &bad-entry &error
    make-bad-entry bad-entry? (reason bad-entry-reason))
  (define (reject reason) (raise (make-bad-entry reason)))

  (define (parse-entry datum)
    (unless (and (list? datum) (= (length datum) 3)) (reject 'shape))
    (let ((id (car datum)) (account (cadr datum)) (amount (caddr datum)))
      (unless (and (symbol? id) (symbol? account)) (reject 'identity))
      (unless (and (integer? amount) (exact? amount) (not (zero? amount)))
        (reject 'amount))
      (make-entry id account amount))))
