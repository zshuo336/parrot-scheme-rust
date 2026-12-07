(library (demo ledger)
  (export reconcile)
  (import (rnrs) (demo entry))

  (define (reconcile input)
    (let ((seen (make-eq-hashtable)) (balances (make-eq-hashtable)))
      (define (post! entry)
        (let ((id (entry-id entry)) (account (entry-account entry)))
          (when (hashtable-contains? seen id) (reject 'duplicate))
          (hashtable-set! seen id #t)
          (hashtable-update! balances account
            (lambda (balance) (+ balance (entry-amount entry))) 0)))
      (define (snapshot)
        (let ((accounts (list-sort
                          (lambda (a b) (string<? (symbol->string a) (symbol->string b)))
                          (vector->list (hashtable-keys balances)))))
          (map (lambda (key) (list key (hashtable-ref balances key 0))) accounts)))
      (let loop ((line 1) (accepted 0) (rejected '()))
        (let ((datum (read input)))
          (if (eof-object? datum)
              (list (list 'accepted accepted) (list 'balances (snapshot))
                    (list 'rejected (reverse rejected)))
              (let ((problem
                     (guard (c ((bad-entry? c) (bad-entry-reason c)))
                       (post! (parse-entry datum))
                       #f)))
                (if problem
                    (loop (+ line 1) accepted (cons (list line problem) rejected))
                    (loop (+ line 1) (+ accepted 1) rejected)))))))))
