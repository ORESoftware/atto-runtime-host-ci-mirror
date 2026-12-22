//! Pins the cell oracle against the guest vectors in `tests/policy.atto` and
//! `tests/autonomous-policy.atto`, plus the vendored morph module's own
//! contracts (snapshot layout, `morph_prepare` error precedence, mail
//! dispatch, and the `MorphActor` mailbox trace).

use cell_oracle::morph::{
    morph_can_emit, morph_epoch, morph_payload, morph_prepare, morph_prepare_mail,
    morph_quotient, morph_role, morph_snapshot, morph_valid, MorphActor,
};
use cell_oracle::policy::{
    cell_auto_window, cell_evaluate, cell_generalize, cell_observe, cell_specialization,
    cell_valid_snapshot,
};

/// Mirrors `check_histories` from `tests/policy.atto`: walk every interleaving
/// of numerical/textual observations up to 8 total, then check that
/// `cell_specialization` picks the majority role at the right epoch.
fn check_histories(observed: i64, numerical: i64, textual: i64, numerical_events: i64) -> bool {
    if observed == 8 {
        if numerical != numerical_events {
            return false;
        }
        if textual != 8 - numerical_events {
            return false;
        }
        let mut expected_role = 0;
        if numerical_events > 4 {
            expected_role = 1;
        }
        if numerical_events < 4 {
            expected_role = 2;
        }
        let candidate = cell_specialization(0, numerical, textual, 1);
        if candidate < 0 {
            return false;
        }
        if expected_role == 0 {
            return candidate == 0;
        }
        if morph_epoch(candidate) != 1 {
            return false;
        }
        return morph_role(candidate) == expected_role;
    }
    if !check_histories(
        observed + 1,
        cell_observe(numerical),
        textual,
        numerical_events + 1,
    ) {
        return false;
    }
    check_histories(
        observed + 1,
        numerical,
        cell_observe(textual),
        numerical_events,
    )
}

#[test]
fn policy_vectors_from_tests_policy_atto() {
    // check_histories(0, 0, 0, 0) == true  (guest check #1)
    assert!(check_histories(0, 0, 0, 0));
    // cell_observe edges (checks #2, #3, #8, #9)
    assert_eq!(cell_observe(254), 255);
    assert_eq!(cell_observe(255), 255);
    assert_eq!(cell_observe(-1), -1);
    assert_eq!(cell_observe(256), -1);
    // budget exhaustion before any transition (check #4)
    assert_eq!(cell_specialization(0, 3, 1, 0), -8);
    let val_analyst: i64 = cell_specialization(0, 3, 1, 1);
    // role 0 -> 1 doubles the payload: 0 * 2 = 0, epoch +1.
    assert_eq!(val_analyst, morph_snapshot(1, 1, 0, false));
    // specialization is sticky: a tie and a reversed majority both keep the
    // specialist snapshot (checks #5, #6)
    assert_eq!(cell_specialization(val_analyst, 3, 3, 1), val_analyst);
    assert_eq!(cell_specialization(val_analyst, 3, 4, 1), val_analyst);
    // generalization returns to the canonical generalist snapshot (check #7)
    assert_eq!(
        cell_generalize(val_analyst),
        morph_snapshot(2, 0, 0, false)
    );
    // invalid snapshots and invalid counters (checks #10-#14)
    assert_eq!(cell_specialization(-1, 1, 1, 1), -1);
    assert_eq!(cell_specialization(6144, 1, 1, 1), -1);
    assert_eq!(cell_specialization(val_analyst, -1, 1, 1), -1);
    assert_eq!(cell_specialization(val_analyst, 1, 256, 1), -1);
    assert_eq!(cell_specialization(0, 1, 1, -1), -1);
    // invalid snapshots through cell_generalize (checks #15-#18)
    assert_eq!(cell_generalize(-1), -1);
    assert_eq!(cell_generalize(536870912), -1);
    assert_eq!(cell_generalize(2049), -1);
    assert_eq!(cell_generalize(4096), -1);
    // a tie with budget 0 still succeeds: the tie short-circuit runs before
    // the budget check (check #19)
    assert_eq!(cell_specialization(0, 255, 255, 0), 0);
}

/// Mirrors `check_windows` from `tests/autonomous-policy.atto`: every
/// complete eight-observation window from the generalist snapshot must pick
/// the majority role, and only a genuine transition bumps the epoch.
fn check_windows(numerical: i64) -> bool {
    if numerical == 9 {
        return true;
    }
    let textual = 8 - numerical;
    let actual = cell_auto_window(0, numerical, textual, 1);
    if actual < 0 {
        return false;
    }
    let mut expected = 0;
    if numerical > 4 {
        expected = 1;
    }
    if numerical < 4 {
        expected = 2;
    }
    if morph_role(actual) != expected {
        return false;
    }
    if expected == 0 {
        if actual != 0 {
            return false;
        }
    } else if morph_epoch(actual) != 1 {
        return false;
    }
    check_windows(numerical + 1)
}

#[test]
fn autonomous_policy_vectors() {
    // check_windows(0) == true  (guest check #1)
    assert!(check_windows(0));
    // guest check #2: a no-op window returns the snapshot before the budget
    // check, so budget 0 still succeeds.
    let analyst = cell_auto_window(0, 8, 0, 1);
    assert_eq!(analyst, morph_snapshot(1, 1, 0, false));
    assert_eq!(cell_auto_window(analyst, 4, 4, 0), analyst);
    // guest checks #3-#6: specialist -> generalist -> specialist -> generalist,
    // with the epoch advancing on every genuine transition.
    let generalist = cell_auto_window(analyst, 0, 8, 1);
    assert_eq!(generalist, morph_snapshot(2, 0, 0, false));
    let observer = cell_auto_window(generalist, 0, 8, 1);
    assert_eq!(observer, morph_snapshot(3, 2, 1, false));
    assert_eq!(
        cell_auto_window(observer, 8, 0, 1),
        morph_snapshot(4, 0, 0, false)
    );
    // guest checks #7-#9: disjoint and bounded windows, and any invalid
    // snapshot, all return -1.
    assert_eq!(cell_auto_window(0, 7, 0, 1), -1);
    assert_eq!(cell_auto_window(0, -1, 9, 1), -1);
    assert_eq!(cell_auto_window(-1, 4, 4, 1), -1);
    // guest check #10: the successor retains the current can_emit flag.
    let cap = morph_snapshot(0, 0, 4, true);
    let retained = cell_auto_window(cap, 8, 0, 1);
    assert_eq!(retained, morph_snapshot(1, 1, 8, true));
    assert!(morph_can_emit(retained));
    // guest check #11: the epoch cap surfaces as -5.
    assert_eq!(cell_auto_window(morph_snapshot(65535, 0, 0, false), 8, 0, 1), -5);
    // a genuine transition with an exhausted budget is -8.
    assert_eq!(cell_auto_window(0, 8, 0, 0), -8);
}

/// `cell_evaluate` is the controller-facing dispatcher used by
/// `src/cell.atto`; the guest suite exercises it only indirectly, so pin the
/// dispatch table directly here.
#[test]
fn cell_evaluate_dispatch() {
    let analyst = morph_snapshot(1, 1, 0, false);
    // message 0 generalizes.
    assert_eq!(cell_evaluate(analyst, 0, 0, 0), morph_snapshot(2, 0, 0, false));
    // messages 1 and 2 are invalid requests.
    assert_eq!(cell_evaluate(0, 3, 1, 1), -1);
    assert_eq!(cell_evaluate(0, 3, 1, 2), -1);
    // message 3 specializes with budget 0: a transition needs budget >= 1.
    assert_eq!(cell_evaluate(0, 3, 1, 3), -8);
    // message 4 specializes with budget 1.
    assert_eq!(
        cell_evaluate(0, 3, 1, 4),
        morph_snapshot(1, 1, 0, false)
    );
    // an invalid snapshot still fails through the dispatcher.
    assert_eq!(cell_evaluate(-1, 0, 0, 0), -1);
}

/// `morph_quotient` is the hand-rolled bounded halving the LLVM guest profile
/// uses instead of `/`; pin the documented vectors, then cross-check every
/// combination against the host `/` operator.
#[test]
fn morph_quotient_and_round_trip() {
    // Documented vectors.
    assert_eq!(morph_quotient(0, 2), 0);
    assert_eq!(morph_quotient(1, 2), 0);
    assert_eq!(morph_quotient(2, 2), 1);
    assert_eq!(morph_quotient(3, 2), 1);
    assert_eq!(morph_quotient(14, 2), 7);
    assert_eq!(morph_quotient(1023, 8192), 0);
    assert_eq!(morph_quotient(536868863, 8192), 65535);
    // Cross-check against host division over representative values/units.
    for value in [0i64, 1, 17, 1023, 1024, 4095, 8191, 8192, 262143, 536868863] {
        for unit in [1i64, 2, 3, 1024, 2048, 8192] {
            assert_eq!(morph_quotient(value, unit), value / unit);
        }
    }
    // Canonical-word round trips: snapshot -> epoch/role/payload -> snapshot.
    for word in [0i64, 7, 1024, 2048, 4097, 6143, 8192, 10254, 536868863] {
        assert!(morph_valid(word));
        let rebuilt = morph_snapshot(
            morph_epoch(word),
            morph_role(word),
            morph_payload(word),
            morph_can_emit(word),
        );
        assert_eq!(rebuilt, word);
    }
    // Invalid words: negatives and out-of-range payloads/epochs.
    assert!(!morph_valid(-1));
    assert!(!morph_valid(536870912)); // epoch would be 65536.
    assert!(!morph_valid(2049)); // role 1 with odd payload.
    assert!(!morph_valid(4096)); // role 2 with zero payload.
}

/// The pinned `MorphActor` mailbox trace: from the initial snapshot 7, the
/// mail sequence `-1, 1, 1, -1, 6, -1, 4, -2` produces exactly
/// `[7, 10254, -4, 10254, -10, 10254, 16391]` in the outgoing mailbox, then
/// ends the actor. The second `1` mail fails with -4 because it packs epoch 0
/// while the snapshot has already advanced to epoch 1.
#[test]
fn morph_actor_mailbox_trace() {
    let mut actor = MorphActor::new();
    assert_eq!(actor.snapshot, 7);
    assert!(!actor.ended);

    let echo_1 = actor.receive(-1); // echoes the current snapshot
    assert_eq!(echo_1, Some(7));
    let up = actor.receive(1); // epoch 0->1, role 0->1, payload 7->14
    assert_eq!(up, Some(10254));
    assert_eq!(actor.snapshot, 10254);
    let stale = actor.receive(1); // mail epoch 0 != snapshot epoch 1 => -4
    assert_eq!(stale, Some(-4));
    assert_eq!(actor.snapshot, 10254);
    let echo_2 = actor.receive(-1);
    assert_eq!(echo_2, Some(10254));
    let bad_target = actor.receive(6); // target 2 from role 1 => -10
    assert_eq!(bad_target, Some(-10));
    let echo_3 = actor.receive(-1);
    assert_eq!(echo_3, Some(10254));
    let down = actor.receive(4); // target 0, role 1->0: payload halves 14->7
    assert_eq!(down, Some(16391));
    assert_eq!(actor.snapshot, 16391);
    assert!(actor.receive(-2).is_none()); // terminate, nothing pushed
    assert!(actor.ended);

    assert_eq!(
        actor.mailbox,
        vec![7i64, 10254, -4, 10254, -10, 10254, 16391]
    );
}

/// Pins `morph_prepare` error precedence: each negative code `-1..=-11` is
/// triggered in isolation (all higher-precedence checks pass), then the four
/// successful role transitions and the `retain_emit`-not-`can_emit` successor
/// contract are asserted.
#[test]
fn morph_prepare_error_precedence() {
    // A valid epoch-0 generalist that passes every check up to the one under test.
    let base = morph_snapshot(0, 0, 0, true);
    assert!(morph_valid(base));

    // -1: invalid snapshot word (role 3 is out of range).
    assert_eq!(morph_prepare(1, 1, 6144, 0, 0, true, false, false, 1, false), -1);

    // -2: actor_id <= 0, and -2 again for a mismatched requested actor.
    assert_eq!(morph_prepare(0, 0, base, 0, 0, true, false, false, 1, false), -2);
    assert_eq!(morph_prepare(1, 2, base, 0, 0, true, false, false, 1, false), -2);

    // -3: not authorized.
    assert_eq!(morph_prepare(1, 1, base, 0, 0, false, false, false, 1, false), -3);

    // -4: epoch mismatch (snapshot is epoch 0, caller asks for epoch 1).
    assert_eq!(morph_prepare(1, 1, base, 1, 0, true, false, false, 1, false), -4);

    // -5: epoch cap. A valid snapshot at epoch 65535 cannot advance.
    let cap = morph_snapshot(65535, 0, 0, true);
    assert!(morph_valid(cap));
    assert_eq!(morph_prepare(1, 1, cap, 65535, 0, true, false, false, 1, false), -5);

    // -6: borrowed.
    assert_eq!(morph_prepare(1, 1, base, 0, 0, true, true, false, 1, false), -6);

    // -7: suspended.
    assert_eq!(morph_prepare(1, 1, base, 0, 0, true, false, true, 1, false), -7);

    // -8: budget exhausted (budget < 1).
    assert_eq!(morph_prepare(1, 1, base, 0, 0, true, false, false, 0, false), -8);

    // -9: retain_emit requested but the snapshot cannot emit.
    let mute = morph_snapshot(0, 0, 0, false);
    assert!(morph_valid(mute));
    assert_eq!(morph_prepare(1, 1, mute, 0, 0, true, false, false, 1, true), -9);

    // -10: bad target role. A generalist may only target 1 or 2; a specialist
    // may only target 0.
    assert_eq!(morph_prepare(1, 1, base, 0, 3, true, false, false, 1, false), -10);
    let specialist = morph_snapshot(0, 1, 0, true);
    assert_eq!(morph_prepare(1, 1, specialist, 0, 1, true, false, false, 1, false), -10);

    // -11: payload bounds. 0 -> 1 doubles, so payload must be <= 511; 0 -> 2
    // increments, so payload must be <= 1022.
    let fat = morph_snapshot(0, 0, 512, true);
    assert!(morph_valid(fat));
    assert_eq!(morph_prepare(1, 1, fat, 0, 1, true, false, false, 1, false), -11);
    let full = morph_snapshot(0, 0, 1023, true);
    assert!(morph_valid(full));
    assert_eq!(morph_prepare(1, 1, full, 0, 2, true, false, false, 1, false), -11);

    // Successor transitions, each one-for-one with vendor/morph.atto:
    // 0 -> 1 doubles the payload; 0 -> 2 increments; 1 -> 0 halves via
    // morph_quotient; 2 -> 0 decrements. The epoch always advances.
    let g = morph_snapshot(0, 0, 4, true);
    assert_eq!(morph_prepare(1, 1, g, 0, 1, true, false, false, 1, false),
               morph_snapshot(1, 1, 8, false));
    assert_eq!(morph_prepare(1, 1, g, 0, 2, true, false, false, 1, false),
               morph_snapshot(1, 2, 5, false));
    let s = morph_snapshot(0, 1, 6, true);
    assert_eq!(morph_prepare(1, 1, s, 0, 0, true, false, false, 1, false),
               morph_snapshot(1, 0, 3, false));
    let o = morph_snapshot(0, 2, 5, true);
    assert_eq!(morph_prepare(1, 1, o, 0, 0, true, false, false, 1, false),
               morph_snapshot(1, 0, 4, false));

    // The successor's emit capability is `retain_emit`, NOT the snapshot's own
    // `can_emit`: retain_emit=true keeps emission, retain_emit=false drops it
    // even when the snapshot could emit.
    let emitting = morph_snapshot(0, 0, 4, true);
    assert_eq!(morph_prepare(1, 1, emitting, 0, 1, true, false, false, 1, true),
               morph_snapshot(1, 1, 8, true));
    assert_eq!(morph_prepare(1, 1, emitting, 0, 1, true, false, false, 1, false),
               morph_snapshot(1, 1, 8, false));
    assert!(!morph_can_emit(morph_prepare(1, 1, emitting, 0, 1, true, false, false, 1, false)));
}

/// Pins `morph_prepare_mail`: messages in `[0, 262144)` unpack to
/// `epoch = message / 4`, `target = message % 4`, and the transition runs as
/// actor 1 requesting actor 1 with budget 1 and `retain_emit = false`.
#[test]
fn morph_prepare_mail_dispatch() {
    // Out-of-range messages are rejected before unpacking.
    assert_eq!(morph_prepare_mail(morph_snapshot(1, 0, 0, true), -1), -1);
    assert_eq!(morph_prepare_mail(morph_snapshot(1, 0, 0, true), 262144), -1);

    // message 5 = epoch 1 * 4 + target 1: an epoch-1 generalist becomes a
    // specialist with payload 0 * 2 = 0; the successor cannot emit because the
    // mail front door always passes retain_emit = false.
    let generalist = morph_snapshot(1, 0, 0, true);
    assert_eq!(morph_prepare_mail(generalist, 5), morph_snapshot(2, 1, 0, false));

    // message 6 = epoch 1 * 4 + target 2: generalist -> observer, payload 0 + 1.
    assert_eq!(morph_prepare_mail(generalist, 6), morph_snapshot(2, 2, 1, false));

    // message 4 = epoch 1 * 4 + target 0: a generalist may not target role 0.
    assert_eq!(morph_prepare_mail(generalist, 4), -10);
    // message 7 = epoch 1 * 4 + target 3: target role out of range.
    assert_eq!(morph_prepare_mail(generalist, 7), -10);

    // The packed epoch must match the snapshot's own epoch, else -4.
    assert_eq!(morph_prepare_mail(morph_snapshot(0, 0, 0, true), 5), -4);

    // A specialist at the epoch cap answers -5: message 65535 * 4 = 262140 is
    // the last legal mail word and unpacks to epoch 65535, target 0.
    let capped = morph_snapshot(65535, 1, 0, true);
    assert_eq!(morph_prepare_mail(capped, 262140), -5);

    // Round trip: every legal target word from a fresh epoch-0 generalist
    // either fails with -10 (targets 0 and 3) or lands on the documented
    // successor with the epoch advanced by exactly one.
    for target in 0..4 {
        let mail = 4 + target; // epoch 1 generalist, matching the snapshot below
        let snap = morph_snapshot(1, 0, 4, true);
        match target {
            1 => assert_eq!(morph_prepare_mail(snap, mail), morph_snapshot(2, 1, 8, false)),
            2 => assert_eq!(morph_prepare_mail(snap, mail), morph_snapshot(2, 2, 5, false)),
            _ => assert_eq!(morph_prepare_mail(snap, mail), -10),
        }
    }
}

/// Pins `policy.cell_valid_snapshot`: the policy layer delegates wholesale to
/// the morph layer's validity predicate. Covered exhaustively over words
/// 0..=8192 (every role/payload/emit combination at epoch 0) plus the
/// documented boundary words from `tests/policy.atto`.
#[test]
fn cell_valid_snapshot_boundaries() {
    // Exhaustive local sweep against the morph predicate.
    for word in 0..=8192i64 {
        assert_eq!(cell_valid_snapshot(word), morph_valid(word), "word {word}");
    }

    // Documented boundary words.
    assert!(cell_valid_snapshot(0));    // epoch 0 generalist, silent
    assert!(cell_valid_snapshot(1024)); // emit bit only
    assert!(cell_valid_snapshot(2048)); // role 1, payload 0 (even)
    assert!(!cell_valid_snapshot(2049)); // role 1, payload 1 (odd)
    assert!(!cell_valid_snapshot(4096)); // role 2, payload 0 (role 2 needs payload != 0)
    assert!(!cell_valid_snapshot(6144)); // role 3 is out of range
    assert!(cell_valid_snapshot(536868863)); // documented maximum valid snapshot
    assert!(!cell_valid_snapshot(536870912)); // first word past the max
    assert!(!cell_valid_snapshot(-1)); // negative words are never valid
}
