namespace Atto.Cloud.Contracts.V1;

alias Backend = "java" | "llvm" | "wasm" | "forge" | "net";

model DeploymentIntent {
  version: 1;
  @minLength(1)
  @maxLength(128)
  request_id: string;
  @minLength(1)
  @maxLength(128)
  tenant_id: string;
  backend: Backend;
  @pattern("^sha256:[0-9a-f]{64}(?![\\s\\S])")
  artifact_digest: string;
  @minValue(1048576)
  @maxValue(1099511627776)
  memory_bytes: uint64;
  @minValue(1)
  @maxValue(60000)
  cpu_millis: uint32;
}
