(set-logic QF_LIA)
(declare-const e Int)
(declare-const n Int)
(declare-const p Bool)
(declare-const req Int)
(declare-const op Int)
(define-fun valid ((epoch Int) (live Int) (pending Bool)) Bool
  (and (<= 0 epoch) (<= epoch 65535) (<= 0 live) (<= live 64)
       (=> pending (and (< live 64) (< epoch 65535)))))
(define-fun occupied ((live Int) (pending Bool)) Int (+ live (ite pending 1 0)))
(define-fun admit () Bool
  (and (valid e n p) (= req e) (< e 65535)
       (or (and (= op 1) (not p) (< n 64) (< e 65534))
           (and (= op 2) p)
           (and (= op 3) p)
           (and (= op 4) (not p) (> n 0)))))
(define-fun ne () Int (ite admit (+ e 1) e))
(define-fun nn () Int (ite admit (ite (= op 2) (+ n 1) (ite (= op 4) (- n 1) n)) n))
(define-fun np () Bool (ite admit (= op 1) p))
; Validity is inductive.
(push) (assert (valid e n p)) (assert (not (valid ne nn np))) (check-sat) (pop)
; Total occupied capacity never exceeds 64.
(push) (assert (valid e n p)) (assert (> (occupied nn np) 64)) (check-sat) (pop)
; Commit transfers a reservation without changing total occupied capacity.
(push) (assert admit) (assert (= op 2)) (assert (not (= (occupied nn np) (occupied n p)))) (check-sat) (pop)
; Reserve increments occupancy by one without incrementing live count.
(push) (assert admit) (assert (= op 1)) (assert (or (not (= nn n)) (not (= (occupied nn np) (+ (occupied n p) 1))))) (check-sat) (pop)
; Cancel and retire release exactly one occupied slot.
(push) (assert admit) (assert (or (= op 3) (= op 4))) (assert (not (= (occupied nn np) (- (occupied n p) 1)))) (check-sat) (pop)
; A successful action advances the epoch without wrap.
(push) (assert admit) (assert (or (not (= ne (+ e 1))) (> ne 65535))) (check-sat) (pop)
; A successful action makes its own epoch stale.
(push) (assert admit) (assert (= req ne)) (check-sat) (pop)
; Rejection cannot change the abstract published tuple.
(push) (assert (not admit)) (assert (or (not (= ne e)) (not (= nn n)) (not (= np p)))) (check-sat) (pop)
; A canonical pending reservation has headroom to commit and cancel.
(push) (assert (valid e n p)) (assert p)
(assert (or (not (valid (+ e 1) (+ n 1) false)) (not (valid (+ e 1) n false)))) (check-sat) (pop)
; A reserve cannot strand a new pending reservation at epoch exhaustion.
(push) (assert admit) (assert (= op 1)) (assert (>= ne 65535)) (check-sat) (pop)
; Nonvacuity: each operation is reachable.
(push) (assert admit) (assert (= op 1)) (check-sat) (pop)
(push) (assert admit) (assert (= op 2)) (check-sat) (pop)
(push) (assert admit) (assert (= op 3)) (check-sat) (pop)
(push) (assert admit) (assert (= op 4)) (check-sat) (pop)
; Last valid pending epoch may commit a full population.
(push) (assert admit) (assert (= op 2)) (assert (= e 65534)) (assert (= n 63)) (assert (= nn 64)) (check-sat) (pop)
