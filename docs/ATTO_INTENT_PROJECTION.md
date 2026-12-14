# Deployment-intent AttoLang scalar projection (proposed)

The dependency-free AttoLang projection represents only the numeric v1
version, memory and CPU bounds. The JSON Schema remains normative for the
wire contract.

Run `cargo +1.88.0 test --locked --test atto_projection -- --nocapture`.
The Rust tests compare the complete restricted source against the schema,
reject semantic mutations (including misleading substrings and extra code),
and compare 450 signed-integer boundary combinations with the actual Rust
wire validator. Whole-line comments and whitespace are ignored; no arbitrary
Atto syntax is interpreted.

This is source-level and native host-validator evidence only, not an Atto
compiler/guest execution receipt, JSON decoder in Atto, authorization,
capability grant, or deployment admission. All nonnumeric wire constraints
and authenticated tenant checks remain separate.
