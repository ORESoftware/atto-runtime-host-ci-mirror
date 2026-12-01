(set-logic QF_LIA)
(declare-const e Int)
(declare-const r Int)
(declare-const p Int)
(declare-const c Bool)
(declare-const t Int)
(declare-const keep Bool)
(declare-const request Int)
(declare-const ownerOK Bool)
(declare-const authorized Bool)
(declare-const borrowed Bool)
(declare-const suspended Bool)
(declare-const budget Int)
(define-fun valid ((ep Int) (role Int) (payload Int)) Bool
  (and (<= 0 ep) (<= ep 65535) (<= 0 role) (<= role 2)
       (<= 0 payload) (<= payload 1023)
       (=> (= role 1) (= (mod payload 2) 0))
       (=> (= role 2) (> payload 0))))
(define-fun edge () Bool
  (or (and (= r 0) (= t 1) (<= p 511))
      (and (= r 0) (= t 2) (<= p 1022))
      (and (or (= r 1) (= r 2)) (= t 0))))
(define-fun accepted () Bool
  (and (valid e r p) ownerOK authorized (= request e) (< e 65535)
       (not borrowed) (not suspended) (>= budget 1) (=> keep c) edge))
(define-fun migrated () Int
  (ite (= r 0) (ite (= t 1) (* 2 p) (+ p 1))
       (ite (= r 1) (div p 2) (- p 1))))
(define-fun nextE () Int (ite accepted (+ e 1) e))
(define-fun nextR () Int (ite accepted t r))
(define-fun nextP () Int (ite accepted migrated p))
(define-fun nextC () Bool (ite accepted keep c))
; No accepted transition produces an invalid snapshot.
(push) (assert accepted) (assert (not (valid nextE nextR nextP))) (check-sat) (pop)
; Successful epochs advance exactly once, without wrap.
(push) (assert accepted) (assert (or (not (= nextE (+ e 1))) (> nextE 65535))) (check-sat) (pop)
; Replaying the old epoch cannot satisfy the next request guard.
(push) (assert accepted) (assert (= request nextE)) (check-sat) (pop)
; No escalation of the emit capability.
(push) (assert accepted) (assert (and nextC (not c))) (check-sat) (pop)
; A rejected transition leaves the abstract published tuple unchanged.
(push) (assert (not accepted)) (assert (or (not (= nextE e)) (not (= nextR r)) (not (= nextP p)) (not (= nextC c)))) (check-sat) (pop)
; No direct specialist-to-specialist transition.
(push) (assert accepted) (assert (and (> r 0) (> nextR 0))) (check-sat) (pop)
; All four declared edges have satisfiable witnesses.
(push) (assert accepted) (assert (= r 0)) (assert (= t 1)) (check-sat) (pop)
(push) (assert accepted) (assert (= r 0)) (assert (= t 2)) (check-sat) (pop)
(push) (assert accepted) (assert (= r 1)) (assert (= t 0)) (check-sat) (pop)
(push) (assert accepted) (assert (= r 2)) (assert (= t 0)) (check-sat) (pop)
