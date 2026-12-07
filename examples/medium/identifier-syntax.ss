#!r6rs
(import (for (except (rnrs) identifier-syntax) run expand (meta 2))
        (rnrs mutable-pairs))

(define-syntax identifier-syntax
  (lambda (x)
    (syntax-case x (set!)
      [(_ e)
       #'(lambda (x)
           (syntax-case x ()
             [id (identifier? #'id) #'e]
             [(_ x (... ...)) #'(e x (... ...))]))]
      [(_ (id exp1) ((set! var val) exp2))
       (and (identifier? #'id) (identifier? #'var))
       #'(make-variable-transformer
          (lambda (x)
            (syntax-case x (set!)
              [(set! var val) #'exp2]
              [(id x (... ...)) #'(exp1 x (... ...))]
              [id (identifier? #'id) #'exp1])))])))

(define p (cons 4 5))
(define-syntax head (identifier-syntax (_ (car p)) ((set! _ v) (set-car! p v))))
(define-syntax collect (identifier-syntax list))
(define-syntax combine
  (identifier-syntax (_ (lambda args (cons head args))) ((set! _ v) (set! head v))))
(write (list head (collect) (collect 2 3) (apply collect '(7 8)) (combine 3 4)))
(newline)
(set! combine 15)
(write p)
(newline)
