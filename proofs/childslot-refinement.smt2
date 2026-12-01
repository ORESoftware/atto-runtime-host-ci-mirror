(set-logic QF_LIA)
; Abstract model of current childslot.atto (not emitted-code refinement).
(declare-const g Int)
(declare-const p Int)
(declare-const req Int)
(declare-const op Int)
(declare-const confirmed Bool)
(declare-const other Int)
(define-fun valid ((gen Int) (phase Int)) Bool
  (and (<= 0 gen) (<= gen 65535) (<= 0 phase) (<= phase 3)
       (=> (> phase 0) (> gen 0))))
(define-fun occ ((phase Int)) Int (ite (= phase 0) 0 1))
(define-fun admit () Bool
  (and (valid g p) (= req g)
       (or (and (= op 1) (= p 0) (< g 65535))
           (and (= op 2) (= p 1) confirmed)
           (and (= op 3) (= p 1) confirmed)
           (and (= op 4) (= p 2))
           (and (= op 5) (= p 3) confirmed))))
(define-fun ng () Int (ite (and admit (= op 1)) (+ g 1) g))
(define-fun np () Int (ite admit (ite (= op 1) 1 (ite (= op 2) 2 (ite (= op 4) 3 0))) p))
; Domain closure.
(push) (assert (valid g p)) (assert (not (valid ng np))) (check-sat) (pop)
; Any other 63 slots occupy 0..63; replacing this slot preserves capacity.
(push) (assert (valid g p)) (assert (and (<= 0 other) (<= other 63)))
(assert (or (< (+ other (occ np)) 0) (> (+ other (occ np)) 64))) (check-sat) (pop)
; Occupancy increases only for reserve, decreases only for cancel/reclaim.
(push) (assert (valid g p))
(assert (distinct (- (occ np) (occ p)) (ite admit (ite (= op 1) 1 (ite (or (= op 3) (= op 5)) (- 1) 0)) 0))) (check-sat) (pop)
; Rejection preserves the snapshot.
(push) (assert (not admit)) (assert (or (distinct ng g) (distinct np p))) (check-sat) (pop)
; Stale generation is rejected.
(push) (assert admit) (assert (distinct req g)) (check-sat) (pop)
; Old request cannot match a newly reserved incarnation.
(push) (assert admit) (assert (= op 1)) (assert (<= ng req)) (check-sat) (pop)
; No physical-release transitions without confirmed runtime evidence.
(push) (assert admit) (assert (or (= op 3) (= op 5))) (assert (not confirmed)) (check-sat) (pop)
; Retiring retains capacity until physical release.
(push) (assert admit) (assert (= op 4)) (assert (distinct (occ np) 1)) (check-sat) (pop)
; Repeating a release on the resulting free slot is forbidden.
(push) (assert admit) (assert (or (= op 3) (= op 5)))
(assert (or (and (= op 3) (= np 1)) (and (= op 5) (= np 3)))) (check-sat) (pop)
; Exhaustion blocks reserve but leaves cleanup available.
(push) (assert (valid g p)) (assert (= g 65535)) (assert (= req g)) (assert confirmed)
(assert (or (and (= op 1) (= p 0) admit)
            (and (or (and (= op 3) (= p 1)) (and (= op 4) (= p 2)) (and (= op 5) (= p 3))) (not admit)))) (check-sat) (pop)
; Each edge has a witness.
(push) (assert admit) (assert (= op 1)) (check-sat) (pop)
(push) (assert admit) (assert (= op 2)) (check-sat) (pop)
(push) (assert admit) (assert (= op 3)) (check-sat) (pop)
(push) (assert admit) (assert (= op 4)) (check-sat) (pop)
(push) (assert admit) (assert (= op 5)) (check-sat) (pop)
