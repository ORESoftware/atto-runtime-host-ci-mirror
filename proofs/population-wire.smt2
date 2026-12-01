(set-logic QF_BV)
(declare-const e (_ BitVec 64))
(declare-const n (_ BitVec 64))
(declare-const p Bool)
(declare-const w (_ BitVec 64))
(declare-const op (_ BitVec 64))
(define-fun valid ((ep (_ BitVec 64)) (live (_ BitVec 64)) (pending Bool)) Bool
 (and (bvule ep (_ bv65535 64)) (bvule live (_ bv64 64))
      (=> pending (and (bvult ep (_ bv65535 64)) (bvult live (_ bv64 64))))))
(define-fun pack ((ep (_ BitVec 64)) (live (_ BitVec 64)) (pending Bool)) (_ BitVec 64)
 (bvadd (bvadd (bvmul ep (_ bv256 64)) (bvmul live (_ bv2 64))) (ite pending (_ bv1 64) (_ bv0 64))))
(define-fun epoch ((x (_ BitVec 64))) (_ BitVec 64) (bvlshr x (_ bv8 64)))
(define-fun live ((x (_ BitVec 64))) (_ BitVec 64) (bvlshr (bvand x (_ bv255 64)) (_ bv1 64)))
(define-fun pending ((x (_ BitVec 64))) Bool (= (bvand x (_ bv1 64)) (_ bv1 64)))
(define-fun canonical ((x (_ BitVec 64))) Bool (and (bvult x (_ bv16777216 64)) (valid (epoch x) (live x) (pending x))))
(define-fun packed () (_ BitVec 64) (pack e n p))
; Pack produces a nonnegative 24-bit word.
(push) (assert (valid e n p)) (assert (not (bvult packed (_ bv16777216 64)))) (check-sat) (pop)
; Unpack recovers all components of every admitted tuple.
(push) (assert (valid e n p)) (assert (or (distinct (epoch packed) e) (distinct (live packed) n) (distinct (pending packed) p))) (check-sat) (pop)
; Every admitted word repacks exactly; reserved states are excluded by canonicality.
(push) (assert (canonical w)) (assert (distinct (pack (epoch w) (live w) (pending w)) w)) (check-sat) (pop)
(push) (assert (canonical w)) (assert (or (bvugt (live w) (_ bv64 64)) (and (pending w) (or (= (epoch w) (_ bv65535 64)) (= (live w) (_ bv64 64)))))) (check-sat) (pop)
; Four-op mailbox encoding: multiplication by 64 used by the Atto decoder
; never overflows its admitted range; floor division by 256 yields epoch.
(define-fun mail () (_ BitVec 64) (bvadd (bvmul e (_ bv4 64)) (bvsub op (_ bv1 64))))
(define-fun mail-ok () Bool (and (bvule e (_ bv65535 64)) (bvuge op (_ bv1 64)) (bvule op (_ bv4 64))))
(define-fun expanded () (_ BitVec 64) (bvmul mail (_ bv64 64)))
(push) (assert mail-ok) (assert (or (not (bvult mail (_ bv262144 64))) (not (bvult expanded (_ bv16777216 64))))) (check-sat) (pop)
(push) (assert mail-ok) (assert (or (distinct (epoch expanded) e) (distinct (bvadd (bvsub mail (bvmul (epoch expanded) (_ bv4 64))) (_ bv1 64)) op))) (check-sat) (pop)
; Nonvacuity controls at the upper boundary.
(push) (assert (valid e n p)) (assert (= e (_ bv65535 64))) (assert (= n (_ bv64 64))) (assert (not p)) (assert (canonical packed)) (check-sat) (pop)
(push) (assert mail-ok) (assert (= e (_ bv65535 64))) (assert (= op (_ bv4 64))) (assert (= mail (_ bv262143 64))) (check-sat) (pop)
