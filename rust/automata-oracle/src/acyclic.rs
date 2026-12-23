//! Oracle port of `src/acyclic.atto`: fixed-domain, division-free and
//! recursion-free alternatives to the reference ring/life steps.

/// Mirrors `fnc acyclic_strip(word, high, target)`.
fn acyclic_strip(word: i64, high: i64, target: i64) -> i64 {
    if high > target {
        if word >= high {
            return word - high;
        }
    }
    word
}

/// Mirrors `fnc acyclic_bit(word, weight)`: the explicit 15-stage strip
/// chain (32768 down to 2), then the `r1 >= weight` test.
fn acyclic_bit(word: i64, weight: i64) -> i64 {
    let mut r = word;
    for high in [
        32768i64, 16384, 8192, 4096, 2048, 1024, 512, 256, 128, 64, 32, 16, 8, 4, 2,
    ] {
        r = acyclic_strip(r, high, weight);
    }
    if r >= weight {
        1
    } else {
        0
    }
}

/// Mirrors `fnc acyclic_rule(rule, index)`.
fn acyclic_rule(rule: i64, index: i64) -> i64 {
    match index {
        0 => acyclic_bit(rule, 1),
        1 => acyclic_bit(rule, 2),
        2 => acyclic_bit(rule, 4),
        3 => acyclic_bit(rule, 8),
        4 => acyclic_bit(rule, 16),
        5 => acyclic_bit(rule, 32),
        6 => acyclic_bit(rule, 64),
        _ => acyclic_bit(rule, 128),
    }
}

/// Mirrors `pub fnc acyclic_ring(state, rule)` one-for-one: eight
/// neighborhood terms, each `weight * acyclic_rule(rule, 4*l + 2*c + r)`.
pub fn acyclic_ring(state: i64, rule: i64) -> i64 {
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
    let b = |w: i64| acyclic_bit(state, w);
    1 * acyclic_rule(rule, 4 * b(128) + 2 * b(1) + b(2))
        + 2 * acyclic_rule(rule, 4 * b(1) + 2 * b(2) + b(4))
        + 4 * acyclic_rule(rule, 4 * b(2) + 2 * b(4) + b(8))
        + 8 * acyclic_rule(rule, 4 * b(4) + 2 * b(8) + b(16))
        + 16 * acyclic_rule(rule, 4 * b(8) + 2 * b(16) + b(32))
        + 32 * acyclic_rule(rule, 4 * b(16) + 2 * b(32) + b(64))
        + 64 * acyclic_rule(rule, 4 * b(32) + 2 * b(64) + b(128))
        + 128 * acyclic_rule(rule, 4 * b(64) + 2 * b(128) + b(1))
}

/// Mirrors `fnc acyclic_life_cell(word, weight, count)`.
fn acyclic_life_cell(word: i64, weight: i64, count: i64) -> i64 {
    if count == 3 {
        return weight;
    }
    if count == 2 {
        return weight * acyclic_bit(word, weight);
    }
    0
}

/// Mirrors `pub fnc acyclic_life(word)`: the 16 inlined neighbor sums,
/// factored only into a shared `sum8` helper (addition is commutative).
pub fn acyclic_life(word: i64) -> i64 {
    if word < 0 {
        return -1;
    }
    if word > 65535 {
        return -1;
    }
    let s = |weights: [i64; 8]| -> i64 {
        weights
            .iter()
            .map(|&w| acyclic_bit(word, w))
            .fold(0, |acc, bit| acc + bit)
    };
    acyclic_life_cell(word, 1, s([32768, 4096, 8192, 8, 2, 128, 16, 32]))
        + acyclic_life_cell(word, 2, s([4096, 8192, 16384, 1, 4, 16, 32, 64]))
        + acyclic_life_cell(word, 4, s([8192, 16384, 32768, 2, 8, 32, 64, 128]))
        + acyclic_life_cell(word, 8, s([16384, 32768, 4096, 4, 1, 64, 128, 16]))
        + acyclic_life_cell(word, 16, s([8, 1, 2, 128, 32, 2048, 256, 512]))
        + acyclic_life_cell(word, 32, s([1, 2, 4, 16, 64, 256, 512, 1024]))
        + acyclic_life_cell(word, 64, s([2, 4, 8, 32, 128, 512, 1024, 2048]))
        + acyclic_life_cell(word, 128, s([4, 8, 1, 64, 16, 1024, 2048, 256]))
        + acyclic_life_cell(word, 256, s([128, 16, 32, 2048, 512, 32768, 4096, 8192]))
        + acyclic_life_cell(word, 512, s([16, 32, 64, 256, 1024, 4096, 8192, 16384]))
        + acyclic_life_cell(word, 1024, s([32, 64, 128, 512, 2048, 8192, 16384, 32768]))
        + acyclic_life_cell(word, 2048, s([64, 128, 16, 1024, 256, 16384, 32768, 4096]))
        + acyclic_life_cell(word, 4096, s([2048, 256, 512, 32768, 8192, 8, 1, 2]))
        + acyclic_life_cell(word, 8192, s([256, 512, 1024, 4096, 16384, 1, 2, 4]))
        + acyclic_life_cell(word, 16384, s([512, 1024, 2048, 8192, 32768, 2, 4, 8]))
        + acyclic_life_cell(
            word,
            32768,
            s([1024, 2048, 256, 16384, 4096, 4, 8, 1]),
        )
}