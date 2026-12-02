; Abstract arithmetic: continued successful updates of the same chosen score.
; No claim about role selection, task success frequency, or runtime scheduling.
(set-logic QF_LIA)
(declare-const s Int)
(declare-const m Int)
(declare-const r Int)
(declare-const k Int)
(define-fun valid () Bool (and (<= 0 s 256) (<= 1 m 8) (<= 0 r 16)))
(define-fun d () Int (ite (< r m) r (- m 1)))
(define-fun forgotten () Int (ite (< s d) 0 (- s d)))
(define-fun next () Int (ite (> (+ forgotten m) 256) 256 (+ forgotten m)))
(define-fun rank ((x Int)) Int (- 256 x))
(define-fun remaining ((n Int)) Int (ite (< n 256) (- 256 n) 0))
; State and ranking bounds.
(push) (assert valid) (assert (not (<= 0 next 256))) (check-sat) (pop)
(push) (assert valid) (assert (< s 256)) (assert (>= (rank next) (rank s))) (check-sat) (pop)
(push) (assert valid) (assert (= s 256)) (assert (distinct next 256)) (check-sat) (pop)
; Base and induction step for a success streak of arbitrary nonnegative length.
(push) (assert valid) (assert (> (rank s) (remaining 0))) (check-sat) (pop)
(push) (assert valid) (assert (>= k 0)) (assert (<= (rank s) (remaining k))) (assert (> (rank next) (remaining (+ k 1)))) (check-sat) (pop)
; Invariant implies saturation once at least 256 successes have occurred.
(push) (assert valid) (assert (>= k 256)) (assert (<= (rank s) (remaining k))) (assert (distinct s 256)) (check-sat) (pop)
; Tight worst-case progress, saturation boundary, and mutant stagnation.
(push) (assert valid) (assert (= m 1)) (assert (= r 16)) (assert (= s 0)) (assert (= next 1)) (check-sat) (pop)
(push) (assert valid) (assert (= s 255)) (assert (= next 256)) (check-sat) (pop)
(push) (assert valid) (assert (= r m)) (assert (<= m s 255)) (assert (= (+ (- s r) m) s)) (assert (> next s)) (check-sat) (pop)
