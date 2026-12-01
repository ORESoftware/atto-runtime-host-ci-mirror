(set-logic QF_AUFLIA)
; One serialized update at an arbitrary index of a 64-slot ledger.
; Receipt identity and authenticity are assumed runtime facts, not guest authority.
(declare-const g Int)
(declare-const p Int)
(declare-const c Int)
(declare-const o Int)
(declare-const i Int)
(declare-const j Int)
(declare-const slot Int)
(declare-const token Int)
(declare-const sameLedger Bool)
(declare-const trusted Bool)
(declare-const e Int)
(declare-const other Int)
(declare-const old (Array Int Int))
(define-fun idx ((v Int)) Bool (and (<= 0 v) (< v 64)))
(define-fun valid ((g Int) (p Int) (c Int) (o Int)) Bool
 (and (<= 0 g) (<= g 65535) (<= 0 p) (<= p 5)
      (=> (> p 0) (> g 0))
      (or (and (or (= p 0) (= p 1)) (= c 0) (= o 0))
          (and (= p 2) (<= 1 c) (<= c 4) (= o 1))
          (and (or (= p 3) (= p 4)) (<= 2 c) (<= c 4) (= o 1))
          (and (= p 5) (or (and (= c 0) (= o 0))
             (and (<= 1 c) (<= c 4) (<= 1 o) (<= o 3) (=> (> o 1) (>= c 3))))))))
(define-fun clean () Bool (and (or (= c 0) (= c 4)) (or (= o 0) (= o 3))))
(define-fun admitted () Bool
 (and (valid g p c o) (idx i) (= slot i) (= token g) sameLedger
      (=> (>= e 8) trusted)
      (or (and (= e 1) (= p 0) (< g 65535))
          (and (= e 2) (= p 1))
          (and (= e 3) (= p 2) (= c 2) (= o 1))
          (and (= e 4) (or (= p 1) (= p 2)))
          (and (= e 5) (= p 3))
          (and (= e 6) (or (= p 2) (= p 3) (= p 4)) (>= c 3))
          (and (= e 7) (= p 5) clean)
          (and (or (= e 8) (= e 9)) (= c 1))
          (and (= e 10) (= c 2))
          (and (= e 11) (= c 3))
          (and (= e 12) (= o 1) (>= c 3) (= p 5))
          (and (= e 13) (= o 2)))))
(define-fun ng () Int (ite (and admitted (= e 1)) (+ g 1) g))
(define-fun np () Int (ite admitted (ite (= e 1) 1 (ite (= e 2) 2 (ite (= e 3) 3 (ite (= e 5) 4 (ite (or (= e 4) (= e 6)) 5 (ite (= e 7) 0 p)))))) p))
(define-fun nc () Int (ite admitted (ite (= e 2) 1 (ite (= e 8) 2 (ite (or (= e 9) (= e 10)) 3 (ite (= e 11) 4 (ite (= e 7) 0 c))))) c))
(define-fun no () Int (ite admitted (ite (= e 2) 1 (ite (= e 12) 2 (ite (= e 13) 3 (ite (= e 7) 0 o)))) o))
(define-fun occ ((phase Int)) Int (ite (= phase 0) 0 1))
(define-fun updated () (Array Int Int) (ite admitted (store old i np) old))
; Inductive slot invariant.
(push) (assert (valid g p c o)) (assert (not (valid ng np nc no))) (check-sat) (pop)
; No mutation on rejected event.
(push) (assert (not admitted)) (assert (or (distinct ng g) (distinct np p) (distinct nc c) (distinct no o))) (check-sat) (pop)
; Receipt binding and trust.
(push) (assert admitted) (assert (or (not (idx i)) (distinct slot i) (distinct token g) (not sameLedger))) (check-sat) (pop)
(push) (assert admitted) (assert (>= e 8)) (assert (not trusted)) (check-sat) (pop)
; No release before both obligations satisfied.
(push) (assert admitted) (assert (> p 0)) (assert (= np 0)) (assert (or (distinct e 7) (not clean))) (check-sat) (pop)
; Full-width nonwrapping incarnation.
(push) (assert admitted) (assert (or (< ng g) (> ng 65535) (and (distinct ng g) (distinct e 1)))) (check-sat) (pop)
; A settling slot cannot be published again.
(push) (assert admitted) (assert (= p 5)) (assert (= e 3)) (check-sat) (pop)
; The other 63 slots remain untouched; global occupied count has exact delta.
(push) (assert (idx j)) (assert (distinct i j)) (assert (distinct (select updated j) (select old j))) (check-sat) (pop)
(push) (assert (valid g p c o)) (assert (<= 0 other)) (assert (<= other 63))
(assert (or (< (+ other (occ np)) 0) (> (+ other (occ np)) 64)
 (distinct (- (occ np) (occ p)) (ite admitted (ite (= e 1) 1 (ite (= e 7) (- 1) 0)) 0)))) (check-sat) (pop)
; Exhausted slot can still settle, but never reserve again.
(push) (assert (valid g p c o)) (assert (= g 65535)) (assert (= token g)) (assert (= slot i)) (assert (idx i)) (assert sameLedger)
(assert (or (and (= p 0) (= e 1) admitted) (and (= p 5) clean (= e 7) (not admitted)))) (check-sat) (pop)
; Reachable-edge witnesses are local admissibility witnesses, not liveness proofs.
(push) (assert admitted) (assert (= e 9)) (check-sat) (pop)
(push) (assert admitted) (assert (= e 11)) (check-sat) (pop)
(push) (assert admitted) (assert (= e 13)) (check-sat) (pop)
(push) (assert admitted) (assert (= g 65535)) (assert (= e 7)) (assert (= c 4)) (assert (= o 3)) (check-sat) (pop)
