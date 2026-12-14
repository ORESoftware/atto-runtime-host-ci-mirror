//! Native host-side tenant authorization and generation-CAS contract.
//! Real deployment ingress must use a canonical signed-capability authority.
use std::cell::Cell;
use atto_deployment_reconciler_reference::{
    Desired, Error, Intent, Reconciler, TenantSubmissionAuthority,
};

struct FakeAuthority {
    tenant: String,
    revoked: Cell<bool>,
}
impl FakeAuthority {
    fn new(tenant: &str) -> Self {
        Self { tenant: tenant.to_owned(), revoked: Cell::new(false) }
    }
    fn revoke(&self) { self.revoked.set(true); }
}
impl TenantSubmissionAuthority for FakeAuthority {
    fn authorize_and_apply<T>(
        &self, credential: &[u8], tenant: &str, now_epoch_s: u64,
        operation: impl FnOnce() -> T,
    ) -> Result<T, Error> {
        // Fake only; authentication is the responsibility of the trusted host.
        if credential == b"verified" && tenant == self.tenant &&
            !self.revoked.get() && (100..200).contains(&now_epoch_s) {
            Ok(operation())
        } else {
            Err(Error::UnauthorizedTenant)
        }
    }
}
fn intent(tenant: &str, deployment: &str, request: &str, expected: u64) -> Intent {
    Intent {
        tenant_id: tenant.to_owned(),
        deployment_id: deployment.to_owned(),
        request_id: request.to_owned(),
        expected_revision: expected,
        desired: Desired::Run {
            artifact: format!("sha256:{}", "a".repeat(64)),
        },
    }
}

#[test]
fn forged_token_cannot_mutate_revision_or_consume_request_id() {
    let mut control = Reconciler::default();
    let authority = FakeAuthority::new("Tenant_42");
    let proposal = intent("Tenant_42", "app-one", "Request_42", 0);
    assert_eq!(
        control.submit_authenticated(b"forged", &authority, 120, proposal.clone()),
        Err(Error::UnauthorizedTenant)
    );
    assert_eq!(control.request_count(), 0);
    assert!(control.deployment("Tenant_42", "app-one").is_none());
    assert_eq!(
        control.submit_authenticated(b"verified", &authority, 120, proposal).unwrap(),
        1
    );
    assert_eq!(control.request_count(), 1);
}

#[test]
fn conflicting_replays_and_stale_revisions_are_denied_after_authentication() {
    let mut control = Reconciler::default();
    let authority = FakeAuthority::new("tenant-a");
    let first = intent("tenant-a", "app-one", "request-01", 0);
    assert_eq!(
        control.submit_authenticated(b"verified", &authority, 110, first.clone()), Ok(1)
    );
    assert_eq!(
        control.submit_authenticated(b"verified", &authority, 110, first), Ok(1)
    );
    assert_eq!(
        control.submit_authenticated(
            b"verified", &authority, 110, intent("tenant-a", "app-one", "request-01", 1)
        ), Err(Error::Conflict)
    );
    assert_eq!(
        control.submit_authenticated(
            b"verified", &authority, 110, intent("tenant-a", "app-one", "request-02", 0)
        ), Err(Error::StaleRevision)
    );
    assert_eq!(control.request_count(), 1);
    assert_eq!(control.deployment("tenant-a", "app-one").unwrap().revision, 1);
}

#[test]
fn tenant_confusion_and_revocation_never_advance() {
    let mut control = Reconciler::default();
    let authority = FakeAuthority::new("tenant-a");
    assert_eq!(
        control.submit_authenticated(
            b"verified", &authority, 110, intent("tenant-b", "app-one", "request-01", 0)
        ), Err(Error::UnauthorizedTenant)
    );
    assert_eq!(
        control.submit_authenticated(
            b"verified", &authority, 200, intent("tenant-a", "app-one", "request-01", 0)
        ), Err(Error::UnauthorizedTenant)
    );
    authority.revoke();
    assert_eq!(
        control.submit_authenticated(
            b"verified", &authority, 110, intent("tenant-a", "app-one", "request-01", 0)
        ), Err(Error::UnauthorizedTenant)
    );
    assert_eq!(control.request_count(), 0);
    assert!(control.deployment("tenant-a", "app-one").is_none());
}

#[test]
fn separate_tenants_can_use_same_request_id_without_crossing_generations() {
    let mut control = Reconciler::default();
    let a = FakeAuthority::new("tenant-a");
    let b = FakeAuthority::new("tenant-b");
    assert_eq!(
        control.submit_authenticated(
            b"verified", &a, 110, intent("tenant-a", "app-one", "request-01", 0)
        ), Ok(1)
    );
    assert_eq!(
        control.submit_authenticated(
            b"verified", &b, 110, intent("tenant-b", "app-one", "request-01", 0)
        ), Ok(1)
    );
    assert_eq!(control.request_count(), 2);
    assert!(control.deployment("tenant-a", "app-one").is_some());
    assert!(control.deployment("tenant-b", "app-one").is_some());
}
