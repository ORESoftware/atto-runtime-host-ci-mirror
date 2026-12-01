(set-logic QF_AUFLIA)
(declare-const slots (Array Int Int))
(declare-const k Int)
(declare-const pick Int)
(declare-const j Int)
(declare-const allValid Bool)
(define-fun inRange ((i Int)) Bool (and (<= 0 i) (< i 64)))
(define-fun valid ((w Int)) Bool
 (and (<= 0 w) (< w 524288) (<= (mod w 8) 5)
      (=> (< w 8) (= w 0))))
(define-fun eligible ((i Int)) Bool
 (and (valid (select slots i)) (= (mod (select slots i) 8) 0)
      (< (div (select slots i) 8) 65535)))
; Prefix invariant: pick is either absent or an eligible index within prefix.
(define-fun candidate ((n Int) (p Int)) Bool
 (or (= p (- 1)) (and (<= 0 p) (< p n) (eligible p))))
; Arbitrary earlier index j: no eligible slot precedes the selected index,
; or lies in a scanned prefix with no candidate.
(define-fun minimal ((n Int) (p Int) (probe Int)) Bool
 (=> (and (<= 0 probe) (< probe n) (or (= p (- 1)) (< probe p)))
     (not (eligible probe))))
(define-fun nextPick () Int
 (ite (and (= pick (- 1)) (eligible k)) k pick))
; Base and inductive step of deterministic first-free scan.
(push) (assert (not (and (candidate 0 (- 1)) (minimal 0 (- 1) j)))) (check-sat) (pop)
(push) (assert (inRange k)) (assert (candidate k pick))
(assert (not (candidate (+ k 1) nextPick))) (check-sat) (pop)
(push) (assert (inRange k)) (assert (candidate k pick)) (assert (minimal k pick j))
(assert (not (minimal (+ k 1) nextPick j))) (check-sat) (pop)
; At exit, exhaustion of the scan means no eligible slot at any valid index.
(push) (assert (= pick (- 1))) (assert (minimal 64 pick j))
(assert (inRange j)) (assert (eligible j)) (check-sat) (pop)
(define-fun admit () Bool (and allValid (inRange pick) (eligible pick)))
(define-fun replacement () Int (+ (select slots pick) 9))
(define-fun updated () (Array Int Int) (ite admit (store slots pick replacement) slots))
; A reservation increments generation once and enters reserved phase.
(push) (assert admit)
(assert (or (not (valid replacement)) (distinct (mod replacement 8) 1)
            (distinct (div replacement 8) (+ (div (select slots pick) 8) 1)))) (check-sat) (pop)
; No other slot changes.
(push) (assert admit) (assert (inRange j)) (assert (distinct j pick))
(assert (distinct (select slots j) (select updated j))) (check-sat) (pop)
; Rejection, including malformed table, cannot publish.
(push) (assert (not admit)) (assert (distinct updated slots)) (check-sat) (pop)
(push) (assert (not allValid)) (assert admit) (check-sat) (pop)
; Nonvacuity: first and last indices and exhaustion.
(push) (assert allValid) (assert (= pick 0)) (assert (= (select slots 0) 0))
(assert admit) (assert (= (select updated 0) 9)) (check-sat) (pop)
(push) (assert allValid) (assert (= pick 63)) (assert (= (select slots 63) 524272))
(assert admit) (assert (= (select updated 63) 524281)) (check-sat) (pop)
(push) (assert (= pick (- 1))) (assert (= slots ((as const (Array Int Int)) 524280)))
(assert (not admit)) (assert (= slots updated)) (check-sat) (pop)
