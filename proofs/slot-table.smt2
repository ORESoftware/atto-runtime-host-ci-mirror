(set-logic QF_AUFLIA)
; Abstract table of 64 canonical slot words, with derived occupancy.
; This checks array-store isolation; does not prove runtime authority or compiler refinement.
(declare-const slots (Array Int Int))
(declare-const idx Int)
(declare-const other Int)
(declare-const oldPhase Int)
(declare-const newPhase Int)
(declare-const admitted Bool)
(define-fun in-range ((i Int)) Bool (and (<= 0 i) (< i 64)))
(define-fun occupied ((p Int)) Int (ite (= p 0) 0 1))
(define-fun valid-phase ((p Int)) Bool (and (<= 0 p) (<= p 3)))
(define-fun next () (Array Int Int) (ite admitted (store slots idx newPhase) slots))
(assert (in-range idx))
(assert (valid-phase oldPhase))
(assert (valid-phase newPhase))
(assert (= (select slots idx) oldPhase))
; Every non-target slot stays unchanged, for arbitrary distinct index.
(push) (assert (in-range other)) (assert (distinct idx other))
(assert (distinct (select next other) (select slots other))) (check-sat) (pop)
; A failed operation cannot change the array, including any invalid external index.
(push) (assert (not admitted)) (assert (distinct slots next)) (check-sat) (pop)
; A successful publication changes exactly the selected phase.
(push) (assert admitted) (assert (distinct (select next idx) newPhase)) (check-sat) (pop)
; Derived occupancy: 63 non-target slots contribute 0..63, target contributes 0..1.
(declare-const remaining Int)
(assert (and (<= 0 remaining) (<= remaining 63)))
(define-fun total () Int (+ remaining (occupied oldPhase)))
(define-fun totalNext () Int (+ remaining (occupied (select next idx))))
(push) (assert (or (< totalNext 0) (> totalNext 64))) (check-sat) (pop)
(push) (assert (distinct (- totalNext total) (ite admitted (- (occupied newPhase) (occupied oldPhase)) 0))) (check-sat) (pop)
(push) (assert admitted) (assert (= remaining 63)) (assert (= oldPhase 0)) (assert (= newPhase 1)) (assert (= totalNext 64)) (check-sat) (pop)
(push) (assert admitted) (assert (= remaining 0)) (assert (= oldPhase 3)) (assert (= newPhase 0)) (assert (= totalNext 0)) (check-sat) (pop)
