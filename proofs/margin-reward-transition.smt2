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
(define-fun update ((x Int)) Int
 (ite (< (+ x delta) 0) 0 (ite (> (+ x delta) 256) 256 (+ x delta))))
(define-fun nr () Int (ite task select old))
(define-fun np () Int (ite task (ite (= p 15) 0 (+ p 1)) p))
(define-fun na () Int (ite (and task (= select 0)) (update a) a))
(define-fun nb () Int (ite (and task (= select 1)) (update b) b))
(define-fun nc () Int (ite (and task (= select 2)) (update c) c))
(define-fun nextOK () Bool
 (and (or (= nr (- 1)) (permitted nr)) (<= 0 np 15) (scoreOK na) (scoreOK nb) (scoreOK nc)))
; State preservation, permitted incumbent, invalid-mail nonpublication.
(push) (assert (not nextOK)) (check-sat) (pop)
(push) (assert task) (assert (not (permitted nr))) (check-sat) (pop)
(push) (assert (not task)) (assert (or (distinct nr old) (distinct np p) (distinct na a) (distinct nb b) (distinct nc c))) (check-sat) (pop)
; Only selected score changes, bounded magnitude, exploitation improvement.
(push) (assert task) (assert (or (and (distinct nr 0) (distinct na a)) (and (distinct nr 1) (distinct nb b)) (and (distinct nr 2) (distinct nc c)))) (check-sat) (pop)
(push) (assert task) (assert (or (> (- na a) mag) (> (- a na) mag) (> (- nb b) mag) (> (- b nb) mag) (> (- nc c) mag) (> (- c nc) mag))) (check-sat) (pop)
(push) (assert task) (assert (not explore)) (assert (permitted old)) (assert (distinct nr old)) (assert (< (- (score nr) (score old)) t)) (check-sat) (pop)
(push) (assert task) (assert (= m 2)) (assert (distinct nr 1)) (check-sat) (pop)
; Exploration and exploitation are deliberately different; below-margin hold.
(push) (assert task) (assert explore) (assert (permitted old)) (assert (distinct nr old)) (assert (< (- (score nr) (score old)) t)) (check-sat) (pop)
(push) (assert task) (assert (not explore)) (assert (permitted old)) (assert (distinct best old)) (assert (= nr old)) (check-sat) (pop)
; A legal switch with exactly the margin, and a saturated positive update.
(push) (assert task) (assert (not explore)) (assert (permitted old)) (assert (distinct nr old)) (assert (= (- (score nr) (score old)) t)) (check-sat) (pop)
(push) (assert task) (assert (= nr 0)) (assert (= msg 1)) (assert (= a 256)) (assert (= na 256)) (check-sat) (pop)
