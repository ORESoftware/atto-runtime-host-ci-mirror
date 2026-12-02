(set-logic QF_LIA)
; Conditional composition model, not a compiler or runtime refinement proof.
(declare-const m Int)
(declare-const t Int)
(declare-const old Int)
(declare-const a Int)
(declare-const b Int)
(declare-const c Int)
(declare-const p Int)
(define-fun allowed ((r Int)) Bool
 (ite (= r 0) (or (= m 1) (= m 3) (= m 5) (= m 7))
 (ite (= r 1) (or (= m 2) (= m 3) (= m 6) (= m 7))
 (and (= r 2) (<= 4 m 7)))))
(define-fun score ((r Int)) Int (ite (= r 0) a (ite (= r 1) b c)))
(define-fun valid () Bool (and (<= 1 m 7) (<= 1 t 8) (<= 0 a 256) (<= 0 b 256) (<= 0 c 256) (<= 0 p 15) (or (= old (- 1)) (allowed old))))
(define-fun explore () Bool (and (< p 3) (allowed p)))
(define-fun best () Int
 (ite (and (allowed 0) (or (not (allowed 1)) (>= a b)) (or (not (allowed 2)) (>= a c))) 0
 (ite (and (allowed 1) (or (not (allowed 2)) (>= b c))) 1 2)))
(define-fun select () Int
 (ite (not valid) (- 1) (ite explore p (ite (= old (- 1)) best
 (ite (>= (- (score best) (score old)) t) best old)))))
(push) (assert valid) (assert (not (allowed select))) (check-sat) (pop)
(push) (assert (not valid)) (assert (distinct select (- 1))) (check-sat) (pop)
(push) (assert valid) (assert explore) (assert (distinct select p)) (check-sat) (pop)
(push) (assert valid) (assert (not explore)) (assert (= old (- 1))) (assert (distinct select best)) (check-sat) (pop)
(push) (assert valid) (assert (not explore)) (assert (allowed old)) (assert (distinct select old)) (assert (< (- (score select) (score old)) t)) (check-sat) (pop)
(push) (assert valid) (assert (not explore)) (assert (allowed old)) (assert (< (- (score best) (score old)) t)) (assert (distinct select old)) (check-sat) (pop)
(push) (assert valid) (assert (not explore)) (assert (allowed old)) (assert (>= (- (score best) (score old)) t)) (assert (distinct select best)) (check-sat) (pop)
; Witness legitimate switch, held specialization, and admitted exploration below margin.
(push) (assert valid) (assert (not explore)) (assert (allowed old)) (assert (distinct select old)) (check-sat) (pop)
(push) (assert valid) (assert (not explore)) (assert (allowed old)) (assert (distinct best old)) (assert (= select old)) (check-sat) (pop)
(push) (assert valid) (assert explore) (assert (allowed old)) (assert (distinct select old)) (assert (< (- (score select) (score old)) t)) (check-sat) (pop)
