# Rust snapshot oracle

`rust/morph-oracle/` is an independent Rust re-implementation of the scalar
snapshot semantics in `src/morph.atto` and the `MorphActor` mailbox state
machine in `src/actor.atto`. It exists so that the packed-word contract can be
checked exhaustively in a fast test suite instead of only through the JVM
guest qualification workflow.

## Scope

Every `.atto` definition is mirrored one-for-one:

| `.atto` | Rust | Notes |
| --- | --- | --- |
| `morph_quotient` | `morph_quotient` | hand-rolled bounded division, no `/` reliance |
| `morph_epoch` | `morph_epoch` | `value / 8192` |
| `morph_role` | `morph_role` | `(value / 2048) % 4` |
| `morph_payload` | `morph_payload` | `value - 1024 * (value / 1024)`, i.e. `value % 1024` via bounded division |
| `morph_can_emit` | `morph_can_emit` | bit 1024 of the word |
| `morph_snapshot` | `morph_snapshot` | re-packs the word |
| `morph_valid` | `morph_valid` | field checks plus re-pack round-trip |
| `morph_prepare` | `morph_prepare` | exact error-code precedence `-1 .. -11` |
| `morph_prepare_mail` | `morph_prepare_mail` | message decode then prepare |
| `MorphActor.receive` | `MorphActor::receive` | mailbox trace in `tests/oracle.rs` |

The snapshot layout is `epoch * 8192 + role * 2048 + payload + (can_emit ?
1024 : 0)` with epoch in `[0, 65536)`, role in `{0, 1, 2}`, payload in
`[0, 1024)`, role 1 requiring an even payload and role 2 requiring a nonzero
payload. The maximum valid word is `536868863`.

## What the tests pin

`tests/oracle.rs` asserts:

- the full scenario of `tests/morph.atto`, including every error code;
- `tests/packed.atto`'s epoch and contender sweeps at epochs 0, 65534 and
  65535 (every lower 13-bit word, both emit states);
- the `tests/actor.atto` mailbox trace (`-1` echoes, stale epoch rejects with
  `-4`, role-1 cannot target 2 with `-10`, `-2` ends the actor);
- error precedence across all eleven failure modes;
- field extractors over the whole valid domain and bounded division against
  true arithmetic.

## Running

```sh
cd rust/morph-oracle
cargo test
```

The workflow `.github/workflows/rust-oracle.yml` runs the same suite on every
pull request.