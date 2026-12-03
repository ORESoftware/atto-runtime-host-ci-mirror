(set-logic QF_LIA)
(declare-const m Int)
(declare-const a Int)
(declare-const b Int)
(declare-const c Int)
(declare-const p Int)
(define-fun permitted ((r Int)) Bool
 (ite (= r 0) (or (= m 1) (= m 3) (= m 5) (= m 7))
 (ite (= r 1) (or (= m 2) (= m 3) (= m 6) (= m 7))
 (and (= r 2) (>= m 4) (<= m 7)))))
(define-fun score ((r Int)) Int (ite (= r 0) a (ite (= r 1) b c)))
(define-fun valid () Bool (and (<= 1 m) (<= m 7) (<= 0 a) (<= a 256) (<= 0 b) (<= b 256) (<= 0 c) (<= c 256) (<= 0 p) (<= p 15)))
(define-fun explore () Bool (and (< p 3) (permitted p)))
(define-fun choose () Int
 (ite (not valid) (- 1)
  (ite explore p
   (ite (and (permitted 0) (or (not (permitted 1)) (>= a b)) (or (not (permitted 2)) (>= a c))) 0
    (ite (and (permitted 1) (or (not (permitted 2)) (>= b c))) 1 2)))))
(declare-const r Int)
(push) (assert valid) (assert (or (< choose 0) (> choose 2))) (check-sat) (pop)
(push) (assert valid) (assert (not (permitted choose))) (check-sat) (pop)
(push) (assert valid) (assert explore) (assert (distinct choose p)) (check-sat) (pop)
(push) (assert valid) (assert (not explore)) (assert (<= 0 r)) (assert (<= r 2)) (assert (permitted r)) (assert (> (score r) (score choose))) (check-sat) (pop)
(push) (assert valid) (assert (not explore)) (assert (<= 0 r)) (assert (< r choose)) (assert (permitted r)) (assert (= (score r) (score choose))) (check-sat) (pop)
(push) (assert (not valid)) (assert (distinct choose (- 1))) (check-sat) (pop)
(push) (assert valid) (assert (= m 1)) (assert (distinct choose 0)) (check-sat) (pop)
(push) (assert valid) (assert (= m 2)) (assert (distinct choose 1)) (check-sat) (pop)
(push) (assert valid) (assert (= m 4)) (assert (distinct choose 2)) (check-sat) (pop)
; Witness denied exploration and allowed exploration.
(push) (assert valid) (assert (= m 4)) (assert (= p 0)) (assert (= choose 2)) (check-sat) (pop)
(push) (assert valid) (assert (= m 3)) (assert (= p 1)) (assert (> a b)) (assert (= choose 1)) (check-sat) (pop)
; Mutation control: unconditional exploration would choose a denied role.
(push) (assert valid) (assert (< p 3)) (assert (not (permitted p))) (assert (distinct p choose)) (check-sat) (pop)
