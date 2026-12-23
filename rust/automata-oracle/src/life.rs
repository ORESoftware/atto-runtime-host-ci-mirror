//! Oracle port of `src/life.atto`: Conway B3/S23 on a 4x4 torus.
//! Bit `4*y+x` is cell `(x, y)`; scalar-only, no in-place updates.

fn life_weight(index: i64) -> i64 {
    if index == 0 {
        return 1;
    }
    2 * life_weight(index - 1)
}

fn life_strip(word: i64, weight: i64) -> i64 {
    if weight > word {
        return word;
    }
    let rest = life_strip(word, weight * 2);
    if rest >= weight {
        return rest - weight;
    }
    rest
}

fn life_bit(word: i64, x: i64, y: i64) -> i64 {
    let weight = life_weight(4 * y + x);
    if life_strip(word, 2 * weight) >= weight {
        1
    } else {
        0
    }
}

fn life_previous(i: i64) -> i64 {
    if i == 0 {
        return 3;
    }
    i - 1
}

fn life_following(i: i64) -> i64 {
    if i == 3 {
        return 0;
    }
    i + 1
}

fn life_count(word: i64, x: i64, y: i64) -> i64 {
    let l = life_previous(x);
    let r = life_following(x);
    let u = life_previous(y);
    let d = life_following(y);
    life_bit(word, l, u)
        + life_bit(word, r, u)
        + life_bit(word, l, y)
        + life_bit(word, r, y)
        + life_bit(word, l, d)
        + life_bit(word, r, d)
        + life_bit(word, x, d)
        + life_bit(word, x, u)
}

fn life_next(word: i64, x: i64, y: i64) -> i64 {
    let count = life_count(word, x, y);
    if count == 3 {
        return life_weight(4 * y + x);
    }
    if count == 2 {
        if life_bit(word, x, y) == 1 {
            return life_weight(4 * y + x);
        }
    }
    0
}

fn life_cells(word: i64, x: i64, y: i64) -> i64 {
    let cell = life_next(word, x, y);
    if x == 3 {
        if y == 3 {
            return cell;
        }
        return cell + life_cells(word, 0, y + 1);
    }
    cell + life_cells(word, x + 1, y)
}

/// Mirrors `pub fnc life_step(word)`: a 16-bit word, or -1 outside 0..65535.
pub fn life_step(word: i64) -> i64 {
    if word < 0 {
        return -1;
    }
    if word > 65535 {
        return -1;
    }
    life_cells(word, 0, 0)
}

fn life_run_valid(word: i64, generations: i64) -> i64 {
    if generations == 0 {
        return word;
    }
    life_run_valid(life_step(word), generations - 1)
}

/// Mirrors `pub fnc life_run(word, generations)`.
pub fn life_run(word: i64, generations: i64) -> i64 {
    if word < 0 {
        return -1;
    }
    if word > 65535 {
        return -1;
    }
    if generations < 0 {
        return -1;
    }
    if generations > 64 {
        return -1;
    }
    life_run_valid(word, generations)
}