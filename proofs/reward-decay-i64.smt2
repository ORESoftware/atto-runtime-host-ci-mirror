; Signed 64-bit source-expression model and independent 65-bit widening oracle.
; This verifies the scalar arithmetic contract, not the compiler's machine code.
(set-logic QF_BV)
(declare-const s (_ BitVec 64))
(declare-const a (_ BitVec 64))
(define-fun zero () (_ BitVec 64) (_ bv0 64))
(define-fun invalid () (_ BitVec 64) (bvnot zero))
(define-fun valid () Bool
 (and (bvsge s zero) (bvsle s (_ bv256 64))
      (bvsge a zero) (bvsle a (_ bv16 64))))
(define-fun actual () (_ BitVec 64)
 (ite (not valid) invalid (ite (bvslt s a) zero (bvsub s a))))
(define-fun wideS () (_ BitVec 65) ((_ sign_extend 1) s))
(define-fun wideA () (_ BitVec 65) ((_ sign_extend 1) a))
(define-fun wideDiff () (_ BitVec 65) (bvsub wideS wideA))
(define-fun oracle () (_ BitVec 65)
 (ite (or (bvslt wideS (_ bv0 65)) (bvsgt wideS (_ bv256 65))
          (bvslt wideA (_ bv0 65)) (bvsgt wideA (_ bv16 65)))
      (bvnot (_ bv0 65))
      (ite (bvslt wideDiff (_ bv0 65)) (_ bv0 65) wideDiff)))
; Signed widening equivalence, range, exact subtraction when performed.
(push) (assert (distinct ((_ sign_extend 1) actual) oracle)) (check-sat) (pop)
(push) (assert valid) (assert (or (bvslt actual zero) (bvsgt actual s))) (check-sat) (pop)
(push) (assert valid) (assert (bvsge s a)) (assert (distinct ((_ sign_extend 1) (bvsub s a)) wideDiff)) (check-sat) (pop)
(push) (assert valid) (assert (bvslt s a)) (assert (distinct actual zero)) (check-sat) (pop)
(push) (assert (not valid)) (assert (distinct actual invalid)) (check-sat) (pop)
; No nonnegative result for any signed invalid input, including extreme values.
(push) (assert (bvsge actual zero)) (assert (not valid)) (check-sat) (pop)
; A no-clamp mutant is distinguishable by a valid input.
(push) (assert valid) (assert (distinct (bvsub s a) actual)) (check-sat) (pop)
; A no-validation mutant is distinguishable by invalid input.
(push) (assert (not valid)) (assert (distinct (ite (bvslt s a) zero (bvsub s a)) actual)) (check-sat) (pop)
; Valid upper corner has exact nonzero result.
(push) (assert (= s (_ bv256 64))) (assert (= a (_ bv16 64))) (assert (= actual (_ bv240 64))) (check-sat) (pop)
; Minimum signed score and maximum signed amount are rejected.
(push) (assert (= s #x8000000000000000)) (assert (= a #x7fffffffffffffff)) (assert (= actual invalid)) (check-sat) (pop)
