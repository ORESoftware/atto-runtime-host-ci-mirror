(set-logic QF_LIA)
; One slot of a serialized ledger. Token = (slot, generation).
; Witness booleans stand for authenticated runtime facts, not user messages.
(declare-const slot Int)
(declare-const target Int)
(declare-const g Int)
(declare-const token Int)
(declare-const phase Int)
(declare-const op Int)
(declare-const witness Bool)
(define-fun valid () Bool (and (<= 0 slot) (< slot 64) (<= 0 g) (<= g 65535) (<= 0 phase) (<= phase 3) (=> (> phase 0) (> g 0))))
(define-fun admit () Bool
  (and valid (= slot target) (= token g)
    (or (and (= op 1) (= phase 0) (< g 65535))
        (and (= op 2) (= phase 1) witness)
        (and (= op 3) (= phase 2) witness)
        (and (= op 4) (= phase 1) witness)
        (and (= op 5) (= phase 3) witness)
        (and (= op 6) (= phase 2) witness))))
(define-fun ng () Int (ite (and admit (= op 1)) (+ g 1) g))
(define-fun np () Int (ite admit (ite (= op 1) 1 (ite (= op 2) 2 (ite (= op 3) 3 0))) phase))
; Inductive domain and nonzero active incarnation.
(push) (assert valid) (assert (not (and (<= 0 ng) (<= ng 65535) (<= 0 np) (<= np 3) (=> (> np 0) (> ng 0))))) (check-sat) (pop)
; Rejection preserves published state.
(push) (assert (not admit)) (assert (or (not (= ng g)) (not (= np phase)))) (check-sat) (pop)
; Wrong slot or generation never admits.
(push) (assert admit) (assert (or (not (= slot target)) (not (= token g)))) (check-sat) (pop)
; Generation advances only on successful reserve.
(push) (assert valid) (assert (not (= ng (ite (and admit (= op 1)) (+ g 1) g)))) (check-sat) (pop)
; Old incarnations cannot match the newly reserved generation.
(push) (assert admit) (assert (= op 1)) (assert (<= ng token)) (check-sat) (pop)
; Release needs correct active phase and trusted witness.
(push) (assert admit) (assert (or (= op 4) (= op 5) (= op 6))) (assert (or (= phase 0) (not witness) (not (= np 0)))) (check-sat) (pop)
; A repeated release cannot be admitted on its post-state (all require active phase).
(push) (assert admit) (assert (or (= op 4) (= op 5) (= op 6))) (assert (or (= np 1) (= np 2) (= np 3))) (check-sat) (pop)
; Exhausted generation prevents reuse but does not strand cleanup.
(push) (assert valid) (assert (= g 65535)) (assert (= target slot)) (assert (= token g)) (assert witness) (assert (or (and (= phase 0) (= op 1) admit) (and (or (and (= phase 1) (= op 4)) (and (= phase 2) (= op 6)) (and (= phase 3) (= op 5))) (not admit)))) (check-sat) (pop)
; Nonvacuity: every phase change is reachable as an admitted edge.
(push) (assert admit) (assert (= op 1)) (check-sat) (pop)
(push) (assert admit) (assert (= op 2)) (check-sat) (pop)
(push) (assert admit) (assert (= op 3)) (check-sat) (pop)
(push) (assert admit) (assert (= op 4)) (check-sat) (pop)
(push) (assert admit) (assert (= op 5)) (check-sat) (pop)
(push) (assert admit) (assert (= op 6)) (check-sat) (pop)
