(import (rnrs))

;; 折叠大小写后计数，次数相同时按词排序，输出顺序与散列表的遍历顺序无关。
(define (word-count words)
  (let ((counts (make-hashtable string-hash string=?)))
    (for-each
      (lambda (word)
        (hashtable-update! counts (string-foldcase word) (lambda (n) (+ n 1)) 0))
      words)
    (let-values (((keys totals) (hashtable-entries counts)))
      (list-sort
        (lambda (a b)
          (if (= (cdr a) (cdr b))
              (string<? (car a) (car b))
              (> (cdr a) (cdr b))))
        (map cons (vector->list keys) (vector->list totals))))))

(write (word-count '("Straße" "SCHEME" "strasse" "Scheme" "λ")))
(newline)
