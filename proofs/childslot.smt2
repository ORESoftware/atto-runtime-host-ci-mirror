(set-logic QF_LIA)
(declare-const g Int)
(declare-const p Int)
(declare-const req Int)
(declare-const op Int)
(declare-const confirmed Bool)
(define-fun valid ((generation Int) (phase Int)) Bool
 (and (<= 0 generation) (<= generation 65535) (<= 0 phase) (<= phase 3)
      (=> (= generation 0) (= phase 0))))
(define-fun accepted () Bool
 (and (valid g p) (= req g)
  (or (and (= op 1) (= p 0) (< g 65535))
      (and (= op 2) (= p 1) confirmed)
      (and (= op 3) (= p 1) confirmed)
      (and (= op 4) (= p 2))
      (and (= op 5) (= p 3) confirmed))))
(define-fun ng () Int (ite (and accepted (= op 1)) (+ g 1) g))
(define-fun np () Int
 (ite accepted (ite (= op 1) 1 (ite (= op 2) 2 (ite (= op 4) 3 0))) p))
; Inductive canonicality, no generation wrap, reject stale notifications.
(push) (assert (valid g p)) (assert (not (valid ng np))) (check-sat) (pop)
(push) (assert (valid g p)) (assert (or (< ng g) (> ng 65535))) (check-sat) (pop)
(push) (assert accepted) (assert (distinct req g)) (check-sat) (pop)
; Publication is unchanged on rejection.
(push) (assert (not accepted)) (assert (or (distinct ng g) (distinct np p))) (check-sat) (pop)
; Only reserve changes generation, and does so strictly.
(push) (assert accepted) (assert (not (= op 1))) (assert (distinct ng g)) (check-sat) (pop)
(push) (assert accepted) (assert (= op 1)) (assert (or (distinct p 0) (distinct ng (+ g 1)) (distinct np 1))) (check-sat) (pop)
; Releasing an occupied slot requires confirmation of no spawn or retirement.
(push) (assert (valid g p)) (assert (> p 0)) (assert (= np 0))
 (assert (not (and confirmed (or (and (= op 3) (= p 1)) (and (= op 5) (= p 3)))))) (check-sat) (pop)
; Request retirement retains occupancy.
(push) (assert accepted) (assert (= op 4)) (assert (distinct np 3)) (check-sat) (pop)
; A delayed old-generation callback cannot be accepted after reuse.
(push) (assert accepted) (assert (= op 1)) (assert (= req ng)) (check-sat) (pop)
; Exhaustion permits cleanup but no subsequent reserve.
(push) (assert accepted) (assert (= g 65535)) (assert (= op 1)) (check-sat) (pop)
; Nonvacuity: all five operations have witnesses, including final generation cleanup.
(push) (assert accepted) (assert (= op 1)) (assert (= g 65534)) (check-sat) (pop)
(push) (assert accepted) (assert (= op 2)) (assert (= g 65535)) (check-sat) (pop)
(push) (assert accepted) (assert (= op 3)) (assert (= g 65535)) (check-sat) (pop)
(push) (assert accepted) (assert (= op 4)) (assert (= g 65535)) (check-sat) (pop)
(push) (assert accepted) (assert (= op 5)) (assert (= g 65535)) (check-sat) (pop)
