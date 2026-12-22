//! Independent Rust oracle for the scalar morph snapshot semantics implemented by
//! `vendor/morph.atto` (byte-identical to `atto-morph`'s `src/morph.atto`), plus
//! the `MorphActor` mailbox state machine from `atto-morph`'s `src/actor.atto`
//! (not vendored here; ported for parity so the policy layer can be exercised
//! end to end).
//!
//! Every function mirrors the corresponding `.atto` definition one-for-one,
//! including the hand-rolled bounded division (`morph_quotient`) that the LLVM
//! guest profile relies on, the bit layout of the snapshot word, and the exact
//! error-code precedence of `morph_prepare`. The tests in `tests/oracle.rs` pin
//! the oracle against the documented test vectors and structural invariants; the
//! workflow in `.github/workflows/rust-oracle.yml` runs them on every pull request.
//!
//! Snapshot layout: `epoch * 8192 + role * 2048 + payload + (can_emit ? 1024 : 0)`,
//! with epoch in `[0, 65536)`, role in `{0, 1, 2}`, payload in `[0, 1024)`, role 1
//! requiring an even payload, and role 2 requiring a nonzero payload.

/// Bounded integer division for the scalar LLVM guest profile.
///
/// Mirrors `morph_quotient` in `vendor/morph.atto`: returns `value / unit` using
/// repeated halving rather than a hardware divide, so the oracle exercises the
/// same recursion the guest compiles.
pub fn morph_quotient(value: i64, unit: i64) -> i64 {
    if value < unit {
        return 0;
    }
    if value - unit < unit {
        return 1;
    }
    let units = 2 * morph_quotient(value, unit * 2);
    if value - units * unit >= unit {
        return units + 1;
    }
    units
}

/// Epoch field of a snapshot word. Mirrors `morph_epoch`.
pub fn morph_epoch(snapshot: i64) -> i64 {
    morph_quotient(snapshot, 8192)
}

/// Role field of a snapshot word. Mirrors `morph_role`.
pub fn morph_role(snapshot: i64) -> i64 {
    morph_quotient(snapshot - 8192 * morph_epoch(snapshot), 2048)
}

/// Payload field of a snapshot word. Mirrors `morph_payload`.
pub fn morph_payload(snapshot: i64) -> i64 {
    snapshot - 1024 * morph_quotient(snapshot, 1024)
}

/// Emit capability bit of a snapshot word. Mirrors `morph_can_emit`.
pub fn morph_can_emit(snapshot: i64) -> bool {
    let word = morph_quotient(snapshot, 1024);
    word - 2 * morph_quotient(word, 2) == 1
}

/// Packs one snapshot field set into a snapshot word. Mirrors `morph_snapshot`;
/// returns `-1` when any field is out of range or noncanonical.
pub fn morph_snapshot(epoch: i64, role: i64, payload: i64, can_emit: bool) -> i64 {
    if epoch < 0 {
        return -1;
    }
    if epoch >= 65536 {
        return -1;
    }
    if role < 0 {
        return -1;
    }
    if role > 2 {
        return -1;
    }
    if payload < 0 {
        return -1;
    }
    if payload >= 1024 {
        return -1;
    }
    if role == 1 && payload != 2 * morph_quotient(payload, 2) {
        return -1;
    }
    if role == 2 && payload == 0 {
        return -1;
    }
    let word = epoch * 8192 + role * 2048 + payload;
    if can_emit {
        return word + 1024;
    }
    word
}

/// Decodes and validates a snapshot word by re-packing the decoded fields.
/// Mirrors `morph_valid`.
pub fn morph_valid(snapshot: i64) -> bool {
    if snapshot < 0 {
        return false;
    }
    if snapshot >= 536870912 {
        return false;
    }
    morph_snapshot(
        morph_epoch(snapshot),
        morph_role(snapshot),
        morph_payload(snapshot),
        morph_can_emit(snapshot),
    ) == snapshot
}

/// One prepare transition. Mirrors `morph_prepare`; the return value is either a
/// new snapshot word or one of the negative error codes `-1..=-11` documented in
/// `vendor/morph.atto`. Error precedence is part of the contract and is asserted by
/// the tests. Note that the successor snapshot carries `retain_emit` as its
/// emit capability, matching the guest exactly.
#[allow(clippy::too_many_arguments)]
pub fn morph_prepare(
    actor_id: i64,
    requested_actor: i64,
    snapshot: i64,
    epoch: i64,
    target_role: i64,
    authorized: bool,
    borrowed: bool,
    suspended: bool,
    budget: i64,
    retain_emit: bool,
) -> i64 {
    if !morph_valid(snapshot) {
        return -1;
    }
    let snap_epoch = morph_epoch(snapshot);
    let role = morph_role(snapshot);
    let payload = morph_payload(snapshot);
    let can_emit = morph_can_emit(snapshot);
    if actor_id <= 0 {
        return -2;
    }
    if actor_id != requested_actor {
        return -2;
    }
    if !authorized {
        return -3;
    }
    if snap_epoch != epoch {
        return -4;
    }
    if epoch == 65535 {
        return -5;
    }
    if borrowed {
        return -6;
    }
    if suspended {
        return -7;
    }
    if budget < 1 {
        return -8;
    }
    if retain_emit && !can_emit {
        return -9;
    }

    if role == 0 {
        if target_role == 1 {
            if payload > 511 {
                return -11;
            }
            return morph_snapshot(epoch + 1, 1, payload * 2, retain_emit);
        }
        if target_role == 2 {
            if payload > 1022 {
                return -11;
            }
            return morph_snapshot(epoch + 1, 2, payload + 1, retain_emit);
        }
        return -10;
    }
    if target_role != 0 {
        return -10;
    }
    if role == 1 {
        return morph_snapshot(epoch + 1, 0, morph_quotient(payload, 2), retain_emit);
    }
    morph_snapshot(epoch + 1, 0, payload - 1, retain_emit)
}

/// Mailbox front-door transition. Mirrors `morph_prepare_mail`: the message packs
/// `epoch * 4 + target`, then delegates to `morph_prepare` as actor 1 requesting
/// actor 1 with budget 1 and `retain_emit = false`.
pub fn morph_prepare_mail(snapshot: i64, message: i64) -> i64 {
    if message < 0 {
        return -1;
    }
    if message >= 262144 {
        return -1;
    }
    let mail_epoch = morph_quotient(message, 4);
    let target = message - 4 * mail_epoch;
    morph_prepare(
        1,
        1,
        snapshot,
        mail_epoch,
        target,
        true,
        false,
        false,
        1,
        false,
    )
}

/// The `MorphActor` state machine from `atto-morph`'s `src/actor.atto`
/// (not vendored in this repo; ported for parity).
///
/// `on_start` initialises the snapshot to 7. `receive` mirrors the mailbox
/// handler: mail `-2` ends the actor, mail `-1` echoes the current snapshot, and
/// any other value is a `morph_prepare_mail` message whose result is committed
/// when nonnegative and echoed to the actor's outgoing mailbox either way.
#[derive(Debug)]
pub struct MorphActor {
    pub snapshot: i64,
    pub ended: bool,
    /// Values the actor has `send`-ed back to its supervisor.
    pub mailbox: Vec<i64>,
}

impl MorphActor {
    /// Mirrors `on_start`: `self.snapshot = 7`.
    pub fn new() -> Self {
        Self {
            snapshot: 7,
            ended: false,
            mailbox: Vec::new(),
        }
    }

    /// Mirrors the `receive` handler. Returns the value echoed by `send`, or
    /// `None` when the actor ended without sending.
    pub fn receive(&mut self, value: i64) -> Option<i64> {
        if value == -2 {
            self.ended = true;
            return None;
        }
        if value == -1 {
            let snapshot = self.snapshot;
            self.mailbox.push(snapshot);
            return Some(snapshot);
        }
        let prepared = morph_prepare_mail(self.snapshot, value);
        if prepared >= 0 {
            self.snapshot = prepared;
        }
        self.mailbox.push(prepared);
        Some(prepared)
    }
}

impl Default for MorphActor {
    fn default() -> Self {
        Self::new()
    }
}