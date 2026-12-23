//! Full-domain parity and guest-vector tests for the automata oracle.
//!
//! Guest vectors come from `tests/*.atto`; full-domain sweeps pin the
//! laws the JVM suite checks by concatenation (256x256 ring, 65536 life)
//! plus the acyclic/ring and acyclic/life parity laws.

use automata_oracle::{acyclic_life, acyclic_ring, life_run, life_step, ring_run, ring_step};

// ---------------------------------------------------------------------------
// ring_step: guards and fixed vectors (tests/ring.atto)
// ---------------------------------------------------------------------------

#[test]
fn ring_step_guards() {
    assert_eq!(ring_step(-1, 90), -1);
    assert_eq!(ring_step(256, 90), -1);
    assert_eq!(ring_step(0, -1), -1);
    assert_eq!(ring_step(0, 256), -1);
}

#[test]
fn ring_step_vectors() {
    assert_eq!(ring_step(16, 90), 40);
    assert_eq!(ring_step(40, 90), 68);
    assert_eq!(ring_step(1, 170), 128);
    assert_eq!(ring_step(128, 240), 1);
}

/// Independent bit-decomposition oracle, mirroring `oracle_ring` from
/// tests/ring.atto: cell i sees (left, center, right) with wraparound and
/// the rule bit at that neighborhood selects the next cell value.
fn oracle_ring(state: i64, rule: i64) -> i64 {
    fn bit(word: i64, index: i64) -> i64 {
        if index < 0 {
            return bit(word, index + 8);
        }
        if index >= 8 {
            return bit(word, index - 8);
        }
        (word >> index) & 1
    }
    fn build(state: i64, rule: i64, index: i64) -> i64 {
        if index == 8 {
            return 0;
        }
        let left = (index + 7) % 8;
        let right = (index + 1) % 8;
        let neighborhood = 4 * bit(state, left) + 2 * bit(state, index) + bit(state, right);
        bit(rule, neighborhood) + 2 * build(state, rule, index + 1)
    }
    build(state, rule, 0)
}

#[test]
fn ring_step_full_domain_matches_bit_oracle() {
    // The 256x256 sweep tests/ring.atto runs via check_states/check_rules.
    for state in 0..=255i64 {
        for rule in 0..=255i64 {
            assert_eq!(
                ring_step(state, rule),
                oracle_ring(state, rule),
                "ring_step({state}, {rule})"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// ring_run: guards, vectors, laws (tests/run.atto)
// ---------------------------------------------------------------------------

#[test]
fn ring_run_guards() {
    assert_eq!(ring_run(-1, 90, 0), -1);
    assert_eq!(ring_run(256, 90, 0), -1);
    assert_eq!(ring_run(0, -1, 0), -1);
    assert_eq!(ring_run(0, 256, 0), -1);
    assert_eq!(ring_run(0, 90, -1), -1);
    assert_eq!(ring_run(0, 90, 65), -1);
}

#[test]
fn ring_run_vectors() {
    assert_eq!(ring_run(16, 90, 2), 68);
}

#[test]
fn ring_run_laws_over_all_states() {
    // tests/run.atto check_state: identity at 0 generations, one step
    // equals ring_step, and the 4-generation run equals two 2-generation
    // runs composed.
    for state in 0..=255i64 {
        assert_eq!(ring_run(state, 90, 0), state);
        assert_eq!(ring_run(state, 90, 1), ring_step(state, 90));
        assert_eq!(
            ring_run(state, 90, 4),
            ring_run(ring_run(state, 90, 2), 90, 2),
            "composition law at state {state}"
        );
        assert_eq!(ring_run(state, 0, 64), 0);
        assert_eq!(ring_run(state, 255, 64), 255);
    }
}

// ---------------------------------------------------------------------------
// life_step / life_run: guards and vectors (tests/life.atto)
// ---------------------------------------------------------------------------

#[test]
fn life_step_guards_and_vectors() {
    assert_eq!(life_step(-1), -1);
    assert_eq!(life_step(65536), -1);
    assert_eq!(life_step(0), 0);
    assert_eq!(life_step(65535), 0);
    assert_eq!(life_step(51), 51);
    assert_eq!(life_step(36873), 36873);
    assert_eq!(life_step(112), 546);
    assert_eq!(life_step(546), 112);
    assert_eq!(life_step(7), 8226);
    assert_eq!(life_step(8226), 7);
    assert_eq!(life_step(311), 37709);
}

#[test]
fn life_run_vectors() {
    assert_eq!(life_run(311, 2), 1861);
    assert_eq!(life_run(112, 64), 112);
    assert_eq!(life_run(112, 65), -1);
    assert_eq!(life_run(112, -1), -1);
    assert_eq!(life_run(112, 0), 112);
    assert_eq!(life_run(-1, 0), -1);
    assert_eq!(life_run(65536, 0), -1);
}

// ---------------------------------------------------------------------------
// acyclic_ring / acyclic_life: guards and vectors (tests/acyclic.atto)
// ---------------------------------------------------------------------------

#[test]
fn acyclic_ring_guards() {
    assert_eq!(acyclic_ring(-1, 90), -1);
    assert_eq!(acyclic_ring(256, 90), -1);
    assert_eq!(acyclic_ring(0, -1), -1);
    assert_eq!(acyclic_ring(0, 256), -1);
}

#[test]
fn acyclic_ring_vectors() {
    assert_eq!(acyclic_ring(19, 90), 175);
    assert_eq!(acyclic_ring(234, 163), 85);
    assert_eq!(acyclic_ring(51, 58), 221);
    assert_eq!(acyclic_ring(14, 255), 255);
    assert_eq!(acyclic_ring(13, 32), 2);
    assert_eq!(acyclic_ring(12, 65), 233);
    assert_eq!(acyclic_ring(91, 18), 0);
    assert_eq!(acyclic_ring(85, 216), 0);
    assert_eq!(acyclic_ring(200, 5), 10);
    assert_eq!(acyclic_ring(17, 156), 51);
    assert_eq!(acyclic_ring(90, 51), 165);
    assert_eq!(acyclic_ring(163, 202), 147);
    assert_eq!(acyclic_ring(236, 97), 152);
    assert_eq!(acyclic_ring(53, 248), 122);
    assert_eq!(acyclic_ring(126, 143), 63);
    assert_eq!(acyclic_ring(199, 38), 32);
    assert_eq!(acyclic_ring(16, 189), 247);
    assert_eq!(acyclic_ring(89, 84), 83);
    assert_eq!(acyclic_ring(162, 235), 89);
    assert_eq!(acyclic_ring(235, 130), 193);
    assert_eq!(acyclic_ring(52, 25), 209);
    assert_eq!(acyclic_ring(125, 176), 186);
    assert_eq!(acyclic_ring(198, 71), 180);
    assert_eq!(acyclic_ring(15, 222), 159);
    assert_eq!(acyclic_ring(88, 117), 243);
    assert_eq!(acyclic_ring(161, 12), 160);
}

#[test]
fn acyclic_life_vectors() {
    assert_eq!(acyclic_life(0), 0);
    assert_eq!(acyclic_life(65535), 0);
    assert_eq!(acyclic_life(51), 51);
    assert_eq!(acyclic_life(36873), 36873);
    assert_eq!(acyclic_life(112), 546);
    assert_eq!(acyclic_life(546), 112);
    assert_eq!(acyclic_life(7), 8226);
    assert_eq!(acyclic_life(8226), 7);
    assert_eq!(acyclic_life(311), 37709);
    assert_eq!(acyclic_life(37709), 1861);
    assert_eq!(acyclic_life(37), 34);
    assert_eq!(acyclic_life(4088), 8202);
    assert_eq!(acyclic_life(8139), 2);
    assert_eq!(acyclic_life(12190), 10);
    assert_eq!(acyclic_life(16241), 4);
    assert_eq!(acyclic_life(20292), 4382);
    assert_eq!(acyclic_life(24343), 1029);
    assert_eq!(acyclic_life(28394), 8);
    assert_eq!(acyclic_life(32445), 0);
    assert_eq!(acyclic_life(36496), 37561);
}

#[test]
fn acyclic_life_guards() {
    assert_eq!(acyclic_life(-1), -1);
    assert_eq!(acyclic_life(65536), -1);
    // 256 is a valid 16-bit word (the empty board is a still life).
    assert_eq!(acyclic_life(256), 0);
}

// ---------------------------------------------------------------------------
// Parity laws: the division-free acyclic forms agree with the ring/life forms
// ---------------------------------------------------------------------------

#[test]
fn acyclic_ring_matches_ring_step_full_domain() {
    for state in 0..=255i64 {
        for rule in 0..=255i64 {
            assert_eq!(
                acyclic_ring(state, rule),
                ring_step(state, rule),
                "parity at ({state}, {rule})"
            );
        }
    }
}

#[test]
fn acyclic_life_matches_life_step_full_domain() {
    for word in 0..=65535i64 {
        assert_eq!(
            acyclic_life(word),
            life_step(word),
            "parity at word {word}"
        );
    }
}
