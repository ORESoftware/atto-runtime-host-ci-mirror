# Connection gateway intent v1 — proposed hosted deployment contract

This is a versioned companion contract to deployment-intent v1. It does not modify or reinterpret the existing generic deployment request. It describes the **deployment profile** for a long-lived listener plus an ephemeral queue worker bridge.

## Provider profiles admitted by v1

| Provider | Ingress profile | Ingress service | Worker dispatch mode |
|---|---|---|---|
| AWS | raw_tcp_listener | ECS/Fargate + Network Load Balancer | Provider SQS event source -> Lambda, or Atto resident SQS puller -> Lambda |
| AWS | managed_websocket | API Gateway WebSocket | Provider SQS event source -> Lambda, or Atto resident SQS puller -> Lambda |
| GCP | raw_tcp_listener | GKE + external TCP load balancer | Pub/Sub push -> Cloud Run, or Atto resident Pub/Sub puller -> Cloud Run |
| GCP | managed_websocket | Cloud Run WebSocket | Pub/Sub push -> Cloud Run, or Atto resident Pub/Sub puller -> Cloud Run |

The JSON Schema's `oneOf` combinations reject cross-provider or semantically mismatched configurations. For example, an AWS ingress cannot select a GCP Pub/Sub worker adapter.

## Queue dispatch modes

The contract separates two activation strategies for the same worker bridge:

- `aws_sqs_event_source_lambda` / `gcp_pubsub_push_cloud_run`: the cloud provider manages queue detection and invokes the worker. The Atto ChannelActor publishes durable requests and routes replies; it does not run a pull loop.
- `aws_sqs_pull_lambda` / `gcp_pubsub_pull_cloud_run`: a resident Atto ChannelActor (or dedicated Atto queue-dispatcher service) pulls bounded batches and forwards them to the worker adapter. This dispatcher must have `queue_dispatcher_min_replicas >= 1`, a bounded in-flight lease/visibility window, and a running placement. It cannot scale to zero and still claim to consume a pull queue.

For provider-managed activation, `queue_dispatcher_min_replicas` is exactly zero. For raw TCP, `raw_listener_min_replicas` is at least one irrespective of queue mode. For managed WebSocket ingress, raw-listener replicas are exactly zero because the provider WebSocket edge owns the physical connection.

A resident puller must extend visibility/ack deadlines while work is in flight, stop pulling at capacity, and release or allow redelivery after known failure. It must not ACK merely because a worker invocation was started. Queue admission, worker-effect receipt and client delivery remain separate acknowledgements.

## Intent fields and authority

- `request_id` is the idempotency key for control-plane operations.
- `tenant_id` is untrusted request data. The control plane must derive and compare tenant authority from the authenticated principal.
- `deployment_id` is a bounded logical deployment identifier.
- `tls_profile_id` and `reply_channel_id` are opaque, host-managed resource references, never secrets, raw URLs or credentials.
- `raw_raw_listener_min_replicas` is at least one because a raw TCP listener cannot accept connections while its process has scaled to zero. A managed WebSocket edge may use its provider's own front door, but the worker still remains ephemeral.
- `max_connections`, `max_frame_bytes`, `max_inflight_requests` and `heartbeat_interval_ms` are explicit resource budgets.

Schema validation does not authorize a deployment, provision cloud resources, validate TLS configuration, or prove the resulting service is live. The implementation must separately authenticate the caller, enforce per-tenant quotas/capabilities, verify provider availability, and return observable deployment/health receipts.

## Acknowledgement and worker model

AWS SQS event source mappings poll SQS and invoke Lambda in batches; deliveries are at-least-once, so workers must be idempotent and report partial batch failures where used. GCP Pub/Sub push delivers via HTTPS; non-success responses or expired acknowledgement deadlines can cause redelivery. The gateway must not equate queue admission with worker completion or client delivery.

## Compatibility

This schema is additive and separately versioned. Existing `deployment-intent.schema.json`, `deployment-intent.tsp`, and `deployment-intent.wit` remain unchanged. Consumers opt into this contract by its own `$id` and version 1 only after reviewing the matching TypeSpec/WIT projections.

## Non-goals

No actual AWS/GCP resource provisioning, listener implementation, worker adapter, network policy, runtime hosting, billing, or public API launch is performed by adding this contract.


## Coordinated AttoCo implementation proposals

- Network ingress and session policy: [atto-network.rs #5](https://github.com/atto-co/atto-network.rs/pull/5).
- AWS/GCP IaC deployment profiles: [atto-infra #3](https://github.com/atto-co/atto-infra/pull/3).
- Portable AttoLang architecture: [atto-spec #586](https://github.com/atto-lang/atto-spec/pull/586).
- Shared cross-backend session/worker contract: [atto-common-source #287](https://github.com/atto-lang/atto-common-source/pull/287).
- Conformance registry: [atto-platform-conformance #1561](https://github.com/atto-lang/atto-platform-conformance/pull/1561).
