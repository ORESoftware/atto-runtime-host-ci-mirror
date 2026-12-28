//! Deterministic deployment intent reconciler (roadmap task #93).
//! In-memory reference only: no network authority, durable journal, worker,
//! signature verifier, artifact registry, sandbox, or deployment occurs here.
use std::collections::BTreeMap;

pub mod journal;
pub mod file_wal;

pub const MAX_DEPLOYMENTS: usize = 128;
pub const MAX_REQUESTS: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Desired {
    Run { artifact: String },
    Stop,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Intent {
    pub tenant_id: String,
    pub deployment_id: String,
    pub request_id: String,
    pub expected_revision: u64,
    pub desired: Desired,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Phase {
    Admitted,
    Provisioning,
    Healthy,
    RollingBack,
    Failed,
    Stopping,
    Stopped,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deployment {
    pub revision: u64,
    pub phase: Phase,
    pub artifact: Option<String>,
    pub last_healthy: Option<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    Provision { revision: u64, artifact: String },
    Restore { revision: u64, artifact: String },
    Stop { revision: u64 },
    None,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    UnauthorizedTenant,
    Invalid(&'static str),
    Conflict,
    StaleRevision,
    StaleObservation,
    Capacity,
}

fn identifier(text: &str) -> bool {
    let b = text.as_bytes();
    !b.is_empty() && b.len() <= 128 && b[0].is_ascii_alphanumeric() &&
        b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-' || *c == b'_')
}
fn digest(text: &str) -> bool {
    text.len() == 71 && text.starts_with("sha256:") &&
        text.as_bytes()[7..].iter().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
}
impl Intent {
    pub fn validate(&self) -> Result<(), Error> {
        if !identifier(&self.tenant_id) || !identifier(&self.deployment_id) ||
           !identifier(&self.request_id) {
            return Err(Error::Invalid("non-canonical identifier"));
        }
        if let Desired::Run { artifact } = &self.desired {
            if !digest(artifact) { return Err(Error::Invalid("artifact must be pinned")); }
        }
        Ok(())
    }
}

#[derive(Clone, Default, Eq, PartialEq)]
pub struct Reconciler {
    deployments: BTreeMap<(String, String), Deployment>,
    requests: BTreeMap<(String, String), (Intent, u64)>,
}
/// Public ingress authority for the authenticated tenant/deployment request.
/// Production must call the canonical signed-token verifier inside this
/// synchronous callback. A plain tenant string or unaudited adapter is not
/// authentication and must never be accepted as public authority.
pub trait TenantSubmissionAuthority {
    fn authorize_and_apply<T>(
        &self, credential: &[u8], tenant: &str, now_epoch_s: u64,
        operation: impl FnOnce() -> T,
    ) -> Result<T, Error>;
}

impl Reconciler {
    /// Authenticates the exact tenant from the intent before any revision
    /// advance or idempotency-slot allocation. Callers must supply a trusted
    /// authority; `submit` itself remains for journal/internal test use.
    pub fn submit_authenticated(
        &mut self, credential: &[u8], authority: &impl TenantSubmissionAuthority,
        now_epoch_s: u64, intent: Intent,
    ) -> Result<u64, Error> {
        let tenant = intent.tenant_id.clone();
        authority.authorize_and_apply(credential, &tenant, now_epoch_s, ||
            self.submit(&tenant, intent))?
    }

    pub fn deployment(&self, tenant: &str, id: &str) -> Option<&Deployment> {
        self.deployments.get(&(tenant.to_string(), id.to_string()))
    }
    pub fn request_count(&self) -> usize { self.requests.len() }

    /// `trusted_tenant` must be bound to an authenticated principal by the
    /// caller; passing untrusted input here is NOT authorization.
    /// Duplicate *identical* request IDs return their original revision,
    /// including after completion. Mutated replays are rejected.
    pub fn submit(&mut self, trusted_tenant: &str, intent: Intent)
        -> Result<u64, Error> {
        intent.validate()?;
        if trusted_tenant != intent.tenant_id { return Err(Error::UnauthorizedTenant); }
        let request_key = (intent.tenant_id.clone(), intent.request_id.clone());
        if let Some((prior, revision)) = self.requests.get(&request_key) {
            return if prior == &intent { Ok(*revision) } else { Err(Error::Conflict) };
        }
        let key = (intent.tenant_id.clone(), intent.deployment_id.clone());
        let current = self.deployments.get(&key);
        let found_revision = current.map(|d| d.revision).unwrap_or(0);
        if intent.expected_revision != found_revision { return Err(Error::StaleRevision); }
        let next = found_revision.checked_add(1).ok_or(Error::Capacity)?;
        if self.requests.len() >= MAX_REQUESTS ||
           (current.is_none() && self.deployments.len() >= MAX_DEPLOYMENTS) {
            return Err(Error::Capacity);
        }
        let last_healthy = current.and_then(|d| d.last_healthy.clone());
        let (phase, artifact) = match &intent.desired {
            Desired::Run { artifact } => (Phase::Admitted, Some(artifact.clone())),
            Desired::Stop => (Phase::Stopping, current.and_then(|d| d.artifact.clone())),
        };
        self.deployments.insert(key, Deployment {
            revision: next, phase, artifact, last_healthy,
        });
        self.requests.insert(request_key, (intent, next));
        Ok(next)
    }

    /// Pure action plan, NOT a side effect. A trusted worker scheduler must
    /// bind the action to a generation-fenced, authorized execution ticket.
    pub fn plan(&self, tenant: &str, id: &str) -> Action {
        match self.deployment(tenant, id) {
            Some(d) => match d.phase {
                Phase::Admitted => d.artifact.as_ref().map(|artifact|
                    Action::Provision { revision: d.revision, artifact: artifact.clone() })
                    .unwrap_or(Action::None),
                Phase::RollingBack => d.last_healthy.as_ref().map(|artifact|
                    Action::Restore { revision: d.revision, artifact: artifact.clone() })
                    .unwrap_or(Action::None),
                Phase::Stopping => Action::Stop { revision: d.revision },
                _ => Action::None,
            },
            None => Action::None,
        }
    }

    fn observed(&mut self, tenant: &str, id: &str, revision: u64)
        -> Result<&mut Deployment, Error> {
        let d = self.deployments.get_mut(&(tenant.into(), id.into()))
            .ok_or(Error::StaleObservation)?;
        if d.revision != revision { return Err(Error::StaleObservation); }
        Ok(d)
    }

    pub fn mark_dispatched(&mut self, tenant: &str, id: &str, revision: u64)
        -> Result<(), Error> {
        let d = self.observed(tenant, id, revision)?;
        if d.phase != Phase::Admitted { return Err(Error::StaleObservation); }
        d.phase = Phase::Provisioning;
        Ok(())
    }
    pub fn mark_ready(&mut self, tenant: &str, id: &str, revision: u64)
        -> Result<(), Error> {
        let d = self.observed(tenant, id, revision)?;
        if d.phase != Phase::Provisioning { return Err(Error::StaleObservation); }
        d.last_healthy = d.artifact.clone();
        d.phase = Phase::Healthy;
        Ok(())
    }
    pub fn mark_failed(&mut self, tenant: &str, id: &str, revision: u64)
        -> Result<(), Error> {
        let d = self.observed(tenant, id, revision)?;
        if !matches!(d.phase, Phase::Admitted | Phase::Provisioning) {
            return Err(Error::StaleObservation);
        }
        d.phase = if d.last_healthy.is_some() { Phase::RollingBack } else { Phase::Failed };
        Ok(())
    }
    pub fn mark_restored(&mut self, tenant: &str, id: &str, revision: u64)
        -> Result<(), Error> {
        let d = self.observed(tenant, id, revision)?;
        if d.phase != Phase::RollingBack { return Err(Error::StaleObservation); }
        d.artifact = d.last_healthy.clone();
        d.phase = Phase::Healthy;
        Ok(())
    }
    pub fn mark_stopped(&mut self, tenant: &str, id: &str, revision: u64)
        -> Result<(), Error> {
        let d = self.observed(tenant, id, revision)?;
        if d.phase != Phase::Stopping { return Err(Error::StaleObservation); }
        d.artifact = None;
        d.last_healthy = None;
        d.phase = Phase::Stopped;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn digest(c: char) -> String { format!("sha256:{}", c.to_string().repeat(64)) }
    fn run(revision: u64, id: &str, artifact: char) -> Intent {
        Intent { tenant_id: "tenant1".into(), deployment_id: "app".into(),
            request_id: id.into(), expected_revision: revision,
            desired: Desired::Run { artifact: digest(artifact) } }
    }
    #[test] fn admitted_dispatch_ready_flow() {
        let mut r = Reconciler::default();
        assert_eq!(r.submit("tenant1", run(0, "request1", 'a')), Ok(1));
        assert_eq!(r.plan("tenant1", "app"), Action::Provision {
            revision: 1, artifact: digest('a') });
        r.mark_dispatched("tenant1", "app", 1).unwrap();
        r.mark_ready("tenant1", "app", 1).unwrap();
        assert_eq!(r.plan("tenant1", "app"), Action::None);
        assert_eq!(r.deployment("tenant1", "app").unwrap().phase, Phase::Healthy);
    }
    #[test] fn idempotent_replay_and_mutation_rejection() {
        let mut r = Reconciler::default(); let req = run(0, "request1", 'a');
        assert_eq!(r.submit("tenant1", req.clone()), Ok(1));
        assert_eq!(r.submit("tenant1", req), Ok(1));
        assert_eq!(r.request_count(), 1);
        assert_eq!(r.submit("tenant1", run(0, "request1", 'b')), Err(Error::Conflict));
    }
    #[test] fn tenant_boundaries_and_bad_ids() {
        let mut r = Reconciler::default();
        assert_eq!(r.submit("other", run(0, "request1", 'a')), Err(Error::UnauthorizedTenant));
        let mut bad = run(0, "request2", 'a'); bad.request_id = "../path".into();
        assert!(matches!(r.submit("tenant1", bad), Err(Error::Invalid(_))));
        assert!(r.deployment("tenant1", "app").is_none());
    }
    #[test] fn stale_revisions_and_worker_acks_are_fenced() {
        let mut r = Reconciler::default();
        r.submit("tenant1", run(0, "request1", 'a')).unwrap();
        assert_eq!(r.submit("tenant1", run(0, "request2", 'b')), Err(Error::StaleRevision));
        r.submit("tenant1", run(1, "request2", 'b')).unwrap();
        assert_eq!(r.mark_ready("tenant1", "app", 1), Err(Error::StaleObservation));
        r.mark_dispatched("tenant1", "app", 2).unwrap();
        assert_eq!(r.mark_ready("tenant1", "app", 1), Err(Error::StaleObservation));
        r.mark_ready("tenant1", "app", 2).unwrap();
    }
    #[test] fn failed_rollout_plans_rollback_to_last_healthy() {
        let mut r = Reconciler::default();
        r.submit("tenant1", run(0, "request1", 'a')).unwrap();
        r.mark_dispatched("tenant1", "app", 1).unwrap();
        r.mark_ready("tenant1", "app", 1).unwrap();
        r.submit("tenant1", run(1, "request2", 'b')).unwrap();
        r.mark_dispatched("tenant1", "app", 2).unwrap();
        r.mark_failed("tenant1", "app", 2).unwrap();
        assert_eq!(r.plan("tenant1", "app"), Action::Restore {
            revision: 2, artifact: digest('a') });
        r.mark_restored("tenant1", "app", 2).unwrap();
        assert_eq!(r.deployment("tenant1", "app").unwrap().artifact, Some(digest('a')));
        assert_eq!(r.mark_restored("tenant1", "app", 2), Err(Error::StaleObservation));
    }
    #[test] fn failed_first_rollout_has_no_fake_rollback() {
        let mut r = Reconciler::default();
        r.submit("tenant1", run(0, "request1", 'a')).unwrap();
        r.mark_failed("tenant1", "app", 1).unwrap();
        assert_eq!(r.plan("tenant1", "app"), Action::None);
        assert_eq!(r.deployment("tenant1", "app").unwrap().phase, Phase::Failed);
    }
    #[test] fn stop_fences_late_ready_and_clears_last_healthy() {
        let mut r = Reconciler::default();
        r.submit("tenant1", run(0, "request1", 'a')).unwrap();
        r.mark_dispatched("tenant1", "app", 1).unwrap();
        r.mark_ready("tenant1", "app", 1).unwrap();
        let stop = Intent { tenant_id: "tenant1".into(), deployment_id: "app".into(),
            request_id: "stop2".into(), expected_revision: 1, desired: Desired::Stop };
        assert_eq!(r.submit("tenant1", stop), Ok(2));
        assert_eq!(r.plan("tenant1", "app"), Action::Stop { revision: 2 });
        assert_eq!(r.mark_ready("tenant1", "app", 1), Err(Error::StaleObservation));
        r.mark_stopped("tenant1", "app", 2).unwrap();
        assert_eq!(r.deployment("tenant1", "app").unwrap().last_healthy, None);
    }
    #[test] fn cannot_claim_ready_without_dispatch() {
        let mut r = Reconciler::default();
        r.submit("tenant1", run(0, "request1", 'a')).unwrap();
        assert_eq!(r.mark_ready("tenant1", "app", 1), Err(Error::StaleObservation));
    }
}
