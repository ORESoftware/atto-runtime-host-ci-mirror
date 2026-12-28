namespace Atto.Cloud.Contracts.V1;

alias CloudProvider = "aws" | "gcp";
alias GatewayIngressProfile = "raw_tcp_listener" | "managed_websocket";
alias GatewayIngressService = "aws_ecs_fargate_nlb" | "aws_api_gateway_websocket" | "gcp_gke_external_tcp_lb" | "gcp_cloud_run_websocket";
alias GatewayWorkerDispatch = "aws_sqs_event_source_lambda" | "aws_sqs_pull_lambda" | "gcp_pubsub_push_cloud_run" | "gcp_pubsub_pull_cloud_run";

// A non-authoritative deployment request. Authorization must bind the exact
// tenant_id to the authenticated principal at the control-plane boundary.
model ConnectionGatewayIntent {
  version: 1;
  @minLength(1)
  @maxLength(128)
  @pattern("^[A-Za-z0-9][A-Za-z0-9_-]{0,127}(?![\\s\\S])")
  request_id: string;
  @minLength(1)
  @maxLength(128)
  @pattern("^[A-Za-z0-9][A-Za-z0-9_-]{0,127}(?![\\s\\S])")
  tenant_id: string;
  @minLength(3)
  @maxLength(64)
  @pattern("^[a-z][a-z0-9-]{1,62}[a-z0-9](?![\\s\\S])")
  deployment_id: string;
  provider: CloudProvider;
  ingress_profile: GatewayIngressProfile;
  ingress_service: GatewayIngressService;
  worker_dispatch: GatewayWorkerDispatch;
  @minValue(0)
  @maxValue(1000)
  queue_dispatcher_min_replicas: uint32;
  @minValue(0)
  @maxValue(1000)
  raw_listener_min_replicas: uint32;
  @minValue(1)
  @maxValue(1000000)
  max_connections: uint32;
  @minValue(1)
  @maxValue(131072)
  max_frame_bytes: uint32;
  @minValue(1)
  @maxValue(65536)
  max_inflight_requests: uint32;
  @minValue(1000)
  @maxValue(300000)
  heartbeat_interval_ms: uint32;
  @minLength(1)
  @maxLength(128)
  @pattern("^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}(?![\\s\\S])")
  tls_profile_id: string;
  @minLength(1)
  @maxLength(128)
  @pattern("^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}(?![\\s\\S])")
  reply_channel_id: string;
}
