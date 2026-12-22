//! One-for-one port of `src/policy.atto`.
//!
//! Every function mirrors the corresponding `.atto` definition exactly,
//! including validation order and error precedence. Negative returns are the
//! morph error codes surfaced through the policy layer: `-1` invalid input,
//! `-5` epoch cap, `-8` exhausted budget.

use crate::morph::{
    morph_can_emit, morph_epoch, morph_prepare, morph_role, morph_valid,
};

/// Mirrors `policy.cell_valid_snapshot`: a snapshot word is policy-valid
/// exactly when the morph layer accepts it.
pub fn cell_valid_snapshot(snapshot: i64) -> bool {
    morph_valid(snapshot)
}

/// Mirrors `policy.cell_observe`: saturating counter increment.
///
/// Returns `-1` when `count < 0` or `count > 255`, `255` when `count == 255`,
/// and `count + 1` otherwise.
pub fn cell_observe(count: i64) -> i64 {
    if count < 0 {
        return -1;
    }
    if count > 255 {
        return -1;
    }
    if count == 255 {
        return 255;
    }
    count + 1
}

/// Mirrors `policy.cell_specialization`.
///
/// Specialization is sticky until a controller requests a return to
/// generalist: once the snapshot role is nonzero the snapshot is returned
/// unchanged, and a numerical/textual tie also returns the snapshot unchanged
/// (before the budget check, so a tie with budget 0 still succeeds). A
/// majority specializes toward role 1 (analyst) when numerical leads and role
/// 2 (observer) when textual leads, then delegates to `morph_prepare` with the
/// snapshot's own epoch.
pub fn cell_specialization(snapshot: i64, numerical: i64, textual: i64, budget: i64) -> i64 {
    if !cell_valid_snapshot(snapshot) {
        return -1;
    }
    if numerical < 0 {
        return -1;
    }
    if numerical > 255 {
        return -1;
    }
    if textual < 0 {
        return -1;
    }
    if textual > 255 {
        return -1;
    }
    if budget < 0 {
        return -1;
    }
    if morph_role(snapshot) != 0 {
        return snapshot;
    }
    if numerical == textual {
        return snapshot;
    }
    let mut target = 2;
    if numerical > textual {
        target = 1;
    }
    morph_prepare(
        1,
        1,
        snapshot,
        morph_epoch(snapshot),
        target,
        true,
        false,
        false,
        budget,
        false,
    )
}

/// Mirrors `policy.cell_generalize`.
///
/// An already-general snapshot (role 0) is returned unchanged; otherwise the
/// cell transitions back to role 0 at the same epoch, spending one unit of
/// budget. Invalid snapshots return `-1`.
pub fn cell_generalize(snapshot: i64) -> i64 {
    if !cell_valid_snapshot(snapshot) {
        return -1;
    }
    if morph_role(snapshot) == 0 {
        return snapshot;
    }
    morph_prepare(
        1,
        1,
        snapshot,
        morph_epoch(snapshot),
        0,
        true,
        false,
        false,
        1,
        false,
    )
}

/// Mirrors `policy.cell_evaluate`: the controller-facing dispatcher.
///
/// `message == 0` requests generalization, `message < 3` (i.e. 1 or 2) is an
/// invalid request returning `-1`, and any other message specializes with
/// `budget = message - 3`.
pub fn cell_evaluate(snapshot: i64, numerical: i64, textual: i64, message: i64) -> i64 {
    if message == 0 {
        return cell_generalize(snapshot);
    }
    if message < 3 {
        return -1;
    }
    cell_specialization(snapshot, numerical, textual, message - 3)
}

/// Mirrors `policy.cell_auto_window`: one complete, disjoint eight-observation
/// window with a two-vote margin.
///
/// `numerical` and `textual` must each be in `[0, 8]` and sum to exactly 8.
/// An opposing majority first returns a specialist to generalist; the next
/// window can specialize. There is no direct specialist-to-specialist
/// migration. When the computed target equals the current role the snapshot is
/// returned unchanged BEFORE the budget check, so a no-op window with budget 0
/// succeeds while a genuine transition with budget < 1 returns `-8`. The
/// successor snapshot retains the current `can_emit` flag.
pub fn cell_auto_window(snapshot: i64, numerical: i64, textual: i64, budget: i64) -> i64 {
    if !cell_valid_snapshot(snapshot) {
        return -1;
    }
    let role = morph_role(snapshot);
    let epoch = morph_epoch(snapshot);
    if numerical < 0 {
        return -1;
    }
    if numerical > 8 {
        return -1;
    }
    if textual < 0 {
        return -1;
    }
    if textual > 8 {
        return -1;
    }
    if numerical + textual != 8 {
        return -1;
    }
    if budget < 0 {
        return -1;
    }
    let mut target = role;
    if numerical >= textual + 2 {
        if role == 0 {
            target = 1;
        }
        if role == 2 {
            target = 0;
        }
    }
    if textual >= numerical + 2 {
        if role == 0 {
            target = 2;
        }
        if role == 1 {
            target = 0;
        }
    }
    if target == role {
        return snapshot;
    }
    morph_prepare(
        1,
        1,
        snapshot,
        epoch,
        target,
        true,
        false,
        false,
        budget,
        morph_can_emit(snapshot),
    )
}
