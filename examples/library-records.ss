(import (rnrs) (demo counter (1)))
(display (list (next!) (next!) (snapshot)))
(newline)
(guard (condition
         ((counter-limit? condition)
          (list 'limit (counter-limit-value condition))))
  (next!))
