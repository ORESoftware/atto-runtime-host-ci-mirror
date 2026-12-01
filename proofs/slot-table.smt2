(set-logic QF_AUFLIA)
(declare-const old (Array Int Int))
(declare-const i Int)
(declare-const j Int)
(declare-const k Int)
(declare-const replacement Int)
(declare-const tableValid Bool)
(declare-const transitionOK Bool)
(declare-const oldCount Int)
(declare-const newCount Int)
(define-fun indexOK ((x Int)) Bool (and (<= 0 x) (< x 64)))
(define-fun valid ((x Int)) Bool
 (and (<= 0 x) (< x 262144) (=> (< x 4) (= x 0))))
(define-fun occ ((x Int)) Int (ite (= (mod x 4) 0) 0 1))
; Trusted serialized publication, full validation and childslot admission assumed.
(define-fun admitted () Bool
 (and tableValid transitionOK (indexOK i) (valid replacement)))
(define-fun updated () (Array Int Int)
 (ite admitted (store old i replacement) old))
(define-fun delta () Int
 (ite admitted (- (occ replacement) (occ (select old i))) 0))
(define-fun prefix ((n Int) (a Int) (b Int)) Bool
 (and (<= 0 n) (<= n 64) (<= 0 a) (<= a n) (<= 0 b) (<= b n)
      (= (- b a) (ite (< i n) delta 0))))
; Arbitrary slot frame condition, selected replacement, and canonicality.
(push) (assert admitted) (assert (indexOK j)) (assert (distinct i j))
(assert (distinct (select updated j) (select old j))) (check-sat) (pop)
(push) (assert admitted) (assert (distinct (select updated i) replacement)) (check-sat) (pop)
(push) (assert (indexOK j)) (assert (valid (select old j)))
(assert (not (valid (select updated j)))) (check-sat) (pop)
; Invalid index and other rejected operations never publish.
(push) (assert (not admitted)) (assert (distinct updated old)) (check-sat) (pop)
(push) (assert (not (indexOK i))) (assert admitted) (check-sat) (pop)
; Prefix base case and inductive scan step for arbitrary k in 0..63.
(push) (assert (not (prefix 0 0 0))) (check-sat) (pop)
(push) (assert (prefix k oldCount newCount)) (assert (indexOK k))
(assert (not (prefix (+ k 1) (+ oldCount (occ (select old k)))
                             (+ newCount (occ (select updated k)))))) (check-sat) (pop)
; The end of the scan yields global occupancy bound and exact change.
(push) (assert (prefix 64 oldCount newCount))
(assert (or (< newCount 0) (> newCount 64) (distinct (- newCount oldCount) delta))) (check-sat) (pop)
; Nonvacuity: reservation at slot 63, release, rejected invalid index.
(push) (assert admitted) (assert (= i 63)) (assert (= (select old i) 0))
(assert (= replacement 5)) (assert (= delta 1))
(assert (prefix 64 63 64)) (check-sat) (pop)
(push) (assert admitted) (assert (= i 0)) (assert (= (select old i) 7))
(assert (= replacement 4)) (assert (= delta -1))
(assert (prefix 64 64 63)) (check-sat) (pop)
(push) (assert (= i 64)) (assert tableValid) (assert transitionOK)
(assert (not admitted)) (assert (= updated old)) (check-sat) (pop)
