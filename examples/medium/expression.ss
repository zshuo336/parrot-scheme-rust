(import (rnrs))

;; 只解释数字、词法变量、二元加乘及单绑定 let。
(define (interpret form env)
  (define (walk expr) (interpret expr env))
  (cond
    ((number? form) form)
    ((symbol? form)
     (let ((entry (assq form env)))
       (if entry (cdr entry) (assertion-violation 'interpret "未绑定变量" form))))
    ((and (list? form) (= (length form) 3))
     (let ((op (car form)) (left (cadr form)) (right (caddr form)))
       (case op
         ((+) (+ (walk left) (walk right)))
         ((*) (* (walk left) (walk right)))
         ((let)
          (if (and (list? left) (= (length left) 2) (symbol? (car left)))
              (interpret right (cons (cons (car left) (walk (cadr left))) env))
              (assertion-violation 'interpret "无效绑定" left)))
         (else (assertion-violation 'interpret "未知运算符" op)))))
    (else (assertion-violation 'interpret "无效表达式" form))))

(write (list (interpret '(let (x 7) (+ (* x x) (let (x 2) x))) '())
             (guard (c ((assertion-violation? c) 'unbound))
               (interpret 'missing '()))))
(newline)
