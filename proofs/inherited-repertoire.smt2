(set-logic QF_BV)
; Three immutable inherited repertoires. A selector is assumed to satisfy
; the separately checked genome-learning contract; no actor authority proof.
(declare-const root (_ BitVec 3))
(declare-const child (_ BitVec 3))
(declare-const grand (_ BitVec 3))
(declare-const selected (_ BitVec 3))
(define-fun subset ((a (_ BitVec 3)) (b (_ BitVec 3))) Bool (= (bvand a b) a))
(define-fun chain () Bool (and (distinct root #b000) (distinct child #b000) (distinct grand #b000) (subset child root) (subset grand child)))
(define-fun one () Bool (or (= selected #b001) (= selected #b010) (= selected #b100)))
(push) (assert chain) (assert (not (subset grand root))) (check-sat) (pop)
(push) (assert chain) (assert one) (assert (subset selected grand)) (assert (not (subset selected child))) (check-sat) (pop)
(push) (assert chain) (assert one) (assert (subset selected grand)) (assert (not (subset selected root))) (check-sat) (pop)
(push) (assert chain) (assert (= root #b001)) (assert (distinct grand #b001)) (check-sat) (pop)
(push) (assert chain) (assert (= root #b111)) (assert (= child #b011)) (assert (= grand #b001)) (assert (= selected #b001)) (check-sat) (pop)
; Mutation witness: authorize a role outside a nonempty inherited mask.
(push) (assert chain) (assert one) (assert (not (subset selected grand))) (check-sat) (pop)
