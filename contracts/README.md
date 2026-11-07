# Proposed deployment-intent contract (v1)

The v1 **draft** files describe a deploy request's data shape. They do not implement a cloud control plane, and a schema-valid request is **never** authorization to deploy or evidence of tenant isolation.

- JSON Schema 2020-12 is the normative validation boundary. Reject unknown fields, wrong digest syntax, out-of-range resource quotas, unrecognized backends, and malformed identifiers.
- TypeSpec models the same request and constraints for future REST/API generation. This document does not define authentication endpoints or assert a running service.
- WIT describes a possible Wasm host import (prepare) and a typed launch error. Map JSON/TypeSpec snake_case to WIT kebab-case. WIT cannot enforce digest regexes, string limits, quota limits, or version literals: the host **must validate again**.
- tenant_id is **untrusted data**, not proof of tenant identity. The control plane must derive the authorized tenant from authenticated principals and scope all reads/writes against that principal; reject mismatches. The guest/component cannot grant capabilities, authorize itself, choose a different tenant, or bypass quotas.
- A digest **format** check is not a digest-verification check: verify actual downloaded artifact bytes, signatures/provenance, and target backend compatibility before scheduling.
- All resource limits need server-side enforcement and revocation; WIT's result does not imply those runtime security mechanisms exist.

Run python -m pip install -r tests/requirements.txt and python -m unittest discover -s tests -v to check valid/invalid JSON vectors and enum/property parity. The workflow additionally runs tsp compile contracts/v1/deployment-intent.tsp --no-emit. The workflow includes a wasm-tools WIT parser gate, but its execution remains **not verified**. Compiled guest/host adapters, cross-backend execution, authorization integration, and quota-enforcement tests are **not executed** yet; do not claim release readiness from contract-only tests.
