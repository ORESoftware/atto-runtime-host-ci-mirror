//! Oracle port of `src/ring.atto`: an eight-cell elementary cellular
//! automaton word, bit `i` for cell `i`, cell 0 the least significant bit.

/// Mirrors `strip_high_bits(value, weight)`.
fn strip_high_bits(value: i64, weight: i64) -> i64 {
    if weight > value {
        return value;
    }
    let rest = strip_high_bits(value, weight * 2);
    if rest >= weight {
        return rest - weight;
    }
    rest
}

/// Mirrors `bit_at_weight(word, weight)`.
fn bit_at_weight(word: i64, weight: i64) -> i64 {
    if strip_high_bits(word, weight * 2) >= weight {
        1
    } else {
        0
    }
}

/// Mirrors `bit_weight(index)`: `2^index` by recursion.
fn bit_weight(index: i64) -> i64 {
    if index == 0 {
        return 1;
    }
    2 * bit_weight(index - 1)
}

/// Mirrors `ring_next_cells(state, rule, left, center, right)`.
fn ring_next_cells(state: i64, rule: i64, left: i64, center: i64, right: i64) -> i64 {
    let neighborhood = 4 * bit_at_weight(state, left) + 2 * bit_at_weight(state, center)
        + bit_at_weight(state, right);
    let next = center * bit_at_weight(rule, bit_weight(neighborhood));
    if center == 128 {
        return next;
    }
    if right == 128 {
        return next + ring_next_cells(state, rule, center, right, 1);
    }
    next + ring_next_cells(state, rule, center, right, right * 2)
}

/// Mirrors `pub fnc ring_step(state, rule)`: a byte, or -1 outside the domain.
pub fn ring_step(state: i64, rule: i64) -> i64 {
    if state < 0 {
        return -1;
    }
    if state > 255 {
        return -1;
    }
    if rule < 0 {
        return -1;
    }
    if rule > 255 {
        return -1;
    }
    ring_next_cells(state, rule, 128, 1, 2)
}

/// Mirrors `ring_run_valid(state, rule, generations)`.
fn ring_run_valid(state: i64, rule: i64, generations: i64) -> i64 {
    if generations == 0 {
        return state;
    }
    ring_run_valid(ring_step(state, rule), rule, generations - 1)
}

/// Mirrors `pub fnc ring_run(state, rule, generations)`.
pub fn ring_run(state: i64, rule: i64, generations: i64) -> i64 {
    if state < 0 {
        return -1;
    }
    if state > 255 {
        return -1;
    }
    if rule < 0 {
        return -1;
    }
    if rule > 255 {
        return -1;
    }
    if generations < 0 {
        return -1;
    }
    if generations > 64 {
        return -1;
    }
    ring_run_valid(state, rule, generations)
}