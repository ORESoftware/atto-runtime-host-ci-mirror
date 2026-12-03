; Abstract serialized post-binding learning transition.
; Genome validation and initial binding are separate contracts.
(set-logic QF_LIA)
(declare-const m Int)
(declare-const t Int)
(declare-const mag Int)
(declare-const old Int)
(declare-const a Int)
(declare-const b Int)
(declare-const c Int)
(declare-const p Int)
(declare-const msg Int)
(define-fun permitted ((r Int)) Bool
 (ite (= r 0) (or (= m 1) (= m 3) (= m 5) (= m 7))
 (ite (= r 1) (or (= m 2) (= m 3) (= m 6) (= m 7))
 (and (= r 2) (<= 4 m 7)))))
(define-fun scoreOK ((x Int)) Bool (<= 0 x 256))
(define-fun valid () Bool
 (and (<= 1 m 7) (<= 1 t 8) (<= 1 mag 8) (or (= old (- 1)) (permitted old))
 (scoreOK a) (scoreOK b) (scoreOK c) (<= 0 p 15)))
(assert valid)
(define-fun task () Bool (<= 1 msg 3))
(define-fun explore () Bool (and (< p 3) (permitted p)))
(define-fun score ((r Int)) Int (ite (= r 0) a (ite (= r 1) b c)))
(define-fun best () Int
 (ite (and (permitted 0) (or (not (permitted 1)) (>= a b)) (or (not (permitted 2)) (>= a c))) 0
 (ite (and (permitted 1) (or (not (permitted 2)) (>= b c))) 1 2)))
(define-fun select () Int
 (ite explore p (ite (= old (- 1)) best (ite (>= (- (score best) (score old)) t) best old))))
(define-fun delta () Int (ite (= (+ select 1) msg) mag (- mag)))
(define-fun decay ((x Int)) Int (ite (< x 3) 0 (- x 3)))
(define-fun update ((x Int)) Int
 (ite (< (+ x delta) 0) 0 (ite (> (+ x delta) 256) 256 (+ x delta))))
(define-fun nr () Int (ite task select old))
(define-fun np () Int (ite task (ite (= p 15) 0 (+ p 1)) p))
(define-fun na () Int (ite (and task (= select 0)) (update (decay a)) (ite task (decay a) a)))
(define-fun nb () Int (ite (and task (= select 1)) (update (decay b)) (ite task (decay b) b)))
(define-fun nc () Int (ite (and task (= select 2)) (update (decay c)) (ite task (decay c) c)))
(define-fun nextOK () Bool
 (and (or (= nr (- 1)) (permitted nr)) (<= 0 np 15) (scoreOK na) (scoreOK nb) (scoreOK nc)))
; Serialized transition: role selection is from pre-decay scores.
(push) (assert (not nextOK)) (check-sat) (pop)
(push) (assert task) (assert (not (permitted nr))) (check-sat) (pop)
(push) (assert (not task)) (assert (or (distinct nr old) (distinct np p) (distinct na a) (distinct nb b) (distinct nc c))) (check-sat) (pop)
(push) (assert task) (assert (or (and (distinct nr 0) (distinct na (decay a))) (and (distinct nr 1) (distinct nb (decay b))) (and (distinct nr 2) (distinct nc (decay c))))) (check-sat) (pop)
(push) (assert task) (assert (or (> na (+ a mag)) (> nb (+ b mag)) (> nc (+ c mag)) (> (- a na) (+ mag 3)) (> (- b nb) (+ mag 3)) (> (- c nc) (+ mag 3)))) (check-sat) (pop)
(push) (assert task) (assert (not explore)) (assert (permitted old)) (assert (distinct nr old)) (assert (< (- (score nr) (score old)) t)) (check-sat) (pop)
(push) (assert task) (assert (= m 2)) (assert (distinct nr 1)) (check-sat) (pop)
; A punished chosen score never increases.
(push) (assert task) (assert (distinct (+ nr 1) msg)) (assert (or (and (= nr 0) (> na a)) (and (= nr 1) (> nb b)) (and (= nr 2) (> nc c)))) (check-sat) (pop)
; Mutation witnesses: omitted decay of unselected score, early decay altering margin.
(push) (assert task) (assert (distinct nr 0)) (assert (> a 0)) (assert (distinct na a)) (check-sat) (pop)
(push) (assert task) (assert (= m 3)) (assert (= old 0)) (assert (= p 3)) (assert (= t 3)) (assert (= a 0)) (assert (= b 3)) (assert (= nr 1)) (assert (< (- (decay b) (decay a)) t)) (check-sat) (pop)
; Fixed-point floor and saturation are reachable.
(push) (assert task) (assert (= nr 0)) (assert (= a 0)) (assert (distinct msg 1)) (assert (= na 0)) (check-sat) (pop)
(push) (assert task) (assert (= nr 0)) (assert (= a 256)) (assert (= mag 4)) (assert (= msg 1)) (assert (= na 256)) (check-sat) (pop)
