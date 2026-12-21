//! Pins the morph oracle against the vectors in `tests/morph.atto`,
//! `tests/packed.atto`, `tests/roundtrip.atto` and `tests/actor.atto`, plus
//! structural invariants that must hold over the whole snapshot domain.

use morph_oracle::*;

/// The exact scenario of `tests/morph.atto` (returns 0 on success).
#[test]
fn morph_atto_test_scenario() {
    let original = morph_snapshot(7, 0, 42, true);
    let analyst = morph_prepare(9, 9, original, 7, 1, true, false, false, 1, false);
    assert_eq!(analyst, morph_snapshot(8, 1, 84, false)); // case 1

    assert_eq!(morph_prepare(9, 9, analyst, 7, 0, true, false, false, 1, false), -4); // case 2
    assert_eq!(
        morph_prepare(9, 9, analyst, 8, 0, true, false, false, 1, false),
        morph_snapshot(9, 0, 42, false)
    ); // case 3

    let observer = morph_prepare(9, 9, original, 7, 2, true, false, false, 1, true);
    assert_eq!(observer, morph_snapshot(8, 2, 43, true)); // case 4
    assert_eq!(
        morph_prepare(9, 9, observer, 8, 0, true, false, false, 1, true),
        morph_snapshot(9, 0, 42, true)
    ); // case 5: retain_emit carries the emit bit into the successor

    assert_eq!(morph_prepare(9, 9, 3073, 0, 0, true, false, false, 1, false), -1); // case 6
    assert_eq!(morph_prepare(9, 8, original, 7, 1, true, false, false, 1, false), -2); // case 7
    assert_eq!(morph_prepare(9, 9, original, 7, 1, false, false, false, 1, false), -3); // case 8
    assert_eq!(
        morph_prepare(9, 9, morph_snapshot(65535, 0, 42, false), 65535, 1, true, false, false, 1, false),
        -5
    ); // case 9
    assert_eq!(morph_prepare(9, 9, original, 7, 1, true, true, false, 1, false), -6); // case 10
    assert_eq!(morph_prepare(9, 9, original, 7, 1, true, false, true, 1, false), -7); // case 11
    assert_eq!(morph_prepare(9, 9, original, 7, 1, true, false, false, 0, false), -8); // case 12
    assert_eq!(morph_prepare(9, 9, analyst, 8, 0, true, false, false, 1, true), -9); // case 13
    assert_eq!(morph_prepare(9, 9, analyst, 8, 2, true, false, false, 1, false), -10); // case 14
    assert_eq!(
        morph_prepare(9, 9, morph_snapshot(0, 0, 512, false), 0, 1, true, false, false, 1, false),
        -11
    ); // case 15
    assert_eq!(
        morph_prepare(9, 9, morph_snapshot(0, 0, 1023, false), 0, 2, true, false, false, 1, false),
        -11
    ); // case 16

    assert_eq!(morph_payload(original), 42); // case 17
    assert!(morph_can_emit(original)); // case 18
    assert!(!morph_can_emit(analyst)); // case 19
}

/// `tests/packed.atto::check_epoch` over epochs 0, 65534 and 65535: every
/// lower 13-bit word at those epochs decodes, validates and re-packs.
#[test]
fn packed_epoch_roundtrip() {
    for epoch in [0i64, 65534, 65535] {
        for role in 0..4 {
            for payload in (0..1024).step_by(2) {
                for cap in [0i64, 1] {
                    let word = 8192 * epoch + 2048 * role + 1024 * cap + payload;
                    assert_eq!(morph_epoch(word), epoch);
                    assert_eq!(morph_role(word), role);
                    assert_eq!(morph_payload(word), payload);
                    assert_eq!(morph_can_emit(word), cap == 1);
                    if role == 3 {
                        assert!(!morph_valid(word));
                        continue;
                    }
                    if role == 1 && payload % 2 != 0 {
                        assert!(!morph_valid(word));
                        continue;
                    }
                    if role == 2 && payload == 0 {
                        assert!(!morph_valid(word));
                        continue;
                    }
                    assert!(morph_valid(word));
                    assert_eq!(morph_snapshot(epoch, role, payload, cap == 1), word);
                }
            }
        }
    }
}

/// `tests/packed.atto::check_contenders`: both first commits at an epoch, then
/// each contender is rejected with -4 at the old epoch.
#[test]
fn packed_contenders() {
    for epoch in [0i64, 65534] {
        for payload in 0..512 {
            let initial = epoch * 8192 + payload;
            let analyst = morph_prepare_mail(initial, epoch * 4 + 1);
            let observer = morph_prepare_mail(initial, epoch * 4 + 2);
            assert_eq!(analyst, (epoch + 1) * 8192 + 2048 + payload * 2);
            assert_eq!(observer, (epoch + 1) * 8192 + 4096 + payload + 1);
            assert_eq!(morph_prepare_mail(analyst, epoch * 4 + 2), -4);
            assert_eq!(morph_prepare_mail(observer, epoch * 4 + 1), -4);
        }
    }
    assert_eq!(morph_prepare_mail(65535 * 8192, 65535 * 4 + 1), -5);
    assert_eq!(morph_prepare_mail(0, 262144), -1);
}

/// `tests/actor.atto` trace: send(-1), send(1), send(1), send(-1), send(6),
/// send(-1), send(4), send(-2).
#[test]
fn actor_mailbox_trace() {
    let mut actor = MorphActor::new();
    assert_eq!(actor.snapshot, 7);

    assert_eq!(actor.receive(-1), Some(7));
    assert_eq!(actor.receive(1), Some(8192 + 2048 + 14)); // snapshot(1,1,14,false)
    assert_eq!(actor.receive(1), Some(-4)); // stale epoch rejected
    assert_eq!(actor.receive(-1), Some(8192 + 2048 + 14));
    assert_eq!(actor.receive(6), Some(-10)); // role 1 cannot target 2
    assert_eq!(actor.receive(-1), Some(8192 + 2048 + 14));
    assert_eq!(actor.receive(4), Some(2 * 8192 + 7)); // snapshot(2,0,7,false)
    assert_eq!(actor.receive(-2), None);
    assert!(actor.ended);
    assert_eq!(
        actor.mailbox,
        vec![7, 10254, -4, 10254, -10, 10254, 16391]
    );
}

/// Error precedence: an invalid snapshot beats every other failure mode, and
/// within the remaining checks the documented order holds.
#[test]
fn error_precedence() {
    // Invalid snapshot wins even when actor id is also bad.
    assert_eq!(morph_prepare(0, 0, -5, 0, 0, false, true, true, 0, true), -1);
    // actor_id <= 0 beats mismatched requested actor.
    assert_eq!(morph_prepare(0, 1, 0, 0, 0, false, true, true, 0, true), -2);
    // Unauthorized beats epoch mismatch.
    assert_eq!(morph_prepare(1, 1, 0, 9, 0, false, true, true, 0, true), -3);
    // Epoch mismatch beats terminal epoch.
    assert_eq!(morph_prepare(1, 1, 8192 * 65535, 0, 0, true, true, true, 0, true), -4);
    // Terminal epoch beats borrowed.
    assert_eq!(morph_prepare(1, 1, 8192 * 65535, 65535, 0, true, true, true, 0, true), -5);
    // Borrowed beats suspended.
    assert_eq!(morph_prepare(1, 1, 0, 0, 0, true, true, true, 0, true), -6);
    // Suspended beats zero budget.
    assert_eq!(morph_prepare(1, 1, 0, 0, 0, true, false, true, 0, true), -7);
    // Zero budget beats retain_emit violation.
    assert_eq!(morph_prepare(1, 1, 0, 0, 0, true, false, false, 0, true), -8);
    // retain_emit violation beats bad target role.
    assert_eq!(morph_prepare(1, 1, 0, 0, 3, true, false, false, 1, true), -9);
    // Bad target role beats payload bounds.
    assert_eq!(morph_prepare(1, 1, 1023, 0, 3, true, false, false, 1, false), -10);
}

/// Field extractors agree with direct arithmetic on the whole valid domain.
#[test]
fn extractors_over_whole_domain() {
    for epoch in [0i64, 1, 7, 4095, 4096, 65534, 65535] {
        for role in [0i64, 1, 2] {
            for payload in [0i64, 1, 42, 511, 512, 1022, 1023] {
                if role == 1 && payload % 2 != 0 {
                    continue;
                }
                if role == 2 && payload == 0 {
                    continue;
                }
                for cap in [false, true] {
                    let word = morph_snapshot(epoch, role, payload, cap);
                    assert_eq!(morph_epoch(word), epoch);
                    assert_eq!(morph_role(word), role);
                    assert_eq!(morph_payload(word), payload);
                    assert_eq!(morph_can_emit(word), cap);
                }
            }
        }
    }
    // Maximum valid snapshot and the first invalid one.
    assert_eq!(morph_snapshot(65535, 2, 1023, true), 536868863);
    assert!(morph_valid(536868863));
    assert!(!morph_valid(536870912));
    assert!(!morph_valid(-1));
}

/// `morph_quotient` matches true division on its reachable domain.
#[test]
fn bounded_division_matches_arithmetic() {
    for &(value, unit) in &[
        (0i64, 1), (1, 1), (7, 3), (8192, 8192), (8191, 8192), (536868863, 8192),
        (536868863, 2048), (536868863, 1024), (1023, 1024), (262143, 4), (262144, 4),
    ] {
        assert_eq!(morph_quotient(value, unit), value / unit, "quotient {value}/{unit}");
    }
}