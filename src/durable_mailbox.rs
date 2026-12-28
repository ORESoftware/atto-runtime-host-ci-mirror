//! Crash-recoverable, bounded local mailbox journal gated by the existing
//! trusted supervisor's fsynced epoch. This is a host-only reference and
//! deliberately does not execute guest code or claim exactly-once effects.
use crate::supervisor_epoch::{
    checked_append, checked_read, check_open_identity, create_private, open_lock,
    root_secure, safe_regular_file, EpochError, LocalEpochAuthority, SupervisorLease,
};
use fs2::FileExt;
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const PREFIX: &str = "ATTO-MAILBOX-WAL-v1\n";
const MAX_BODY: usize = 1 + 8 + 8 + 16 + 2 + 1024;
const MIN_BODY: usize = MAX_BODY - 1024;
// Each pending message needs one length-prefixed, checksummed empty ACK frame.
const ACK_FRAME_BYTES: u64 = (4 + MIN_BODY + 4) as u64;
const MAX_WAL_CAP: u64 = 8 * 1024 * 1024;
const MAX_PENDING_CAP: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailboxError {
    Epoch(EpochError), Io, InvalidActor, InvalidConfig, InvalidKey,
    InvalidPayload, DuplicateKeyConflict, NotPending, Exhausted,
    Full, Corrupt, TruncatedHead, Poisoned, CrashInjected,
}
impl From<EpochError> for MailboxError {
    fn from(error: EpochError) -> Self { Self::Epoch(error) }
}
impl From<std::io::Error> for MailboxError {
    fn from(_: std::io::Error) -> Self { Self::Io }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingMail {
    pub id: u64,
    pub admitted_epoch: u64,
    pub key: [u8; 16],
    pub payload: Vec<u8>,
}
struct State {
    pending: BTreeMap<u64, PendingMail>,
    by_key: BTreeMap<[u8; 16], (u64, Vec<u8>)>,
    last_id: u64,
    last_epoch: u64,
    valid_end: usize,
}
impl State {
    fn new(end: usize) -> Self {
        Self { pending: BTreeMap::new(), by_key: BTreeMap::new(),
            last_id: 0, last_epoch: 0, valid_end: end }
    }
}
struct HeldLock<'a>(&'a File);
impl Drop for HeldLock<'_> {
    fn drop(&mut self) { let _ = FileExt::unlock(self.0); }
}

/// This is not an authority for actor admission: its lease is minted only
/// by LocalEpochAuthority::claim_next. All journal operations hold that
/// authority's cross-process shared epoch lock until the WAL is fsynced.
/// A second independent advisory lock serializes same-epoch journal writes.
pub struct DurableMailbox {
    authority: LocalEpochAuthority,
    lease: SupervisorLease,
    owner: crate::ActorHandle,
    root: PathBuf,
    wal: PathBuf,
    lock: File,
    local: Mutex<()>,
    header: Vec<u8>,
    max_wal_bytes: u64,
    max_pending: usize,
}
impl DurableMailbox {
    /// root is selected by the trusted operator, never guest input.
    /// Stable client key must come from authenticated ingress. A retry with
    /// the same key and bytes is idempotent even after ambiguous I/O failure.
    pub fn open_supervised(root: &Path, tenant: &str, actor: &str,
        budget: &crate::supervisor_epoch::FencedTenantBudget,
        actor_handle: &crate::ActorHandle,
        max_pending: usize, max_wal_bytes: u64)
        -> Result<Self, MailboxError>
    {
        if actor_handle.actor != actor || actor_handle.tenant != tenant {
            return Err(MailboxError::InvalidActor);
        }
        let lease = budget.mailbox_lease(root,tenant,actor_handle)?;
        Self::open_with_lease(root,tenant,actor,lease,
            actor_handle.clone(),max_pending,max_wal_bytes)
    }
    // Internal test/reference path. Production callers MUST use the signed
    // activation constructor above; a bare epoch lease is not enough.
    fn open_with_lease(root: &Path, tenant: &str, actor: &str,
        lease: SupervisorLease, owner: crate::ActorHandle,
        max_pending: usize, max_wal_bytes: u64) -> Result<Self, MailboxError>
    {
        if !crate::valid_name(actor) { return Err(MailboxError::InvalidActor); }
        if max_pending == 0 || max_pending > MAX_PENDING_CAP
            || !(128..=MAX_WAL_CAP).contains(&max_wal_bytes) {
            return Err(MailboxError::InvalidConfig);
        }
        root_secure(root)?;
        let authority = LocalEpochAuthority::open(root, tenant)?;
        // No path fragments supplied by guest code; canonical tenant is
        // checked by LocalEpochAuthority::open and actor by valid_name.
        let wal = root.join(format!("{tenant}.{actor}.mailbox-v1"));
        let lock = open_lock(&root.join(format!("{tenant}.{actor}.mailbox-lock")))?;
        let header = format!("{PREFIX}{tenant}\n{actor}\n").into_bytes();
        let mailbox = Self { authority, lease, owner, root: root.to_path_buf(), wal,
            lock, local: Mutex::new(()), header, max_wal_bytes, max_pending };
        mailbox.fenced(|| {
            match fs::symlink_metadata(&mailbox.wal) {
                Ok(_) => safe_regular_file(&mailbox.wal)?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    create_private(&mailbox.wal, &mailbox.header)?;
                    File::open(&mailbox.root)?.sync_all()?;
                }
                Err(error) => return Err(error.into()),
            }
            mailbox.scan_repair().map(|_| ())
        })?;
        Ok(mailbox)
    }

    pub fn epoch(&self) -> u64 { self.lease.epoch() }

    // An issued mailbox capability alone is never irrevocable authority.
    // Borrowing the live signed budget throughout the operation rules out a
    // concurrent actor retirement through safe &mut methods in this instance.
    fn authorize(&self, budget: &crate::supervisor_epoch::FencedTenantBudget)
        -> Result<(), MailboxError> {
        budget.require_signed_supervised()?;
        budget.validate_active_actor(&self.owner)?;
        Ok(())
    }

    fn fenced<T>(&self, operation: impl FnOnce() -> Result<T, MailboxError>)
        -> Result<T, MailboxError>
    {
        self.authority.with_current(&self.lease, || {
            let _local = self.local.lock().map_err(|_| MailboxError::Poisoned)?;
            FileExt::lock_exclusive(&self.lock)?;
            let _held = HeldLock(&self.lock);
            operation()
        })?
    }

    fn scan_repair(&self) -> Result<State, MailboxError> {
        let mut file = checked_read(&self.wal)?;
        let len = file.metadata()?.len();
        if len > self.max_wal_bytes { return Err(MailboxError::Full); }
        let mut bytes = Vec::with_capacity(len as usize);
        file.read_to_end(&mut bytes)?;
        if !bytes.starts_with(&self.header) { return Err(MailboxError::TruncatedHead); }
        let mut state = State::new(self.header.len());
        let mut cursor = self.header.len();
        while cursor < bytes.len() {
            if bytes.len() - cursor < 4 { break; } // torn record length
            let size = u32::from_le_bytes(bytes[cursor..cursor+4].try_into()
                .map_err(|_| MailboxError::Corrupt)?) as usize;
            if !(MIN_BODY..=MAX_BODY).contains(&size) { return Err(MailboxError::Corrupt); }
            if bytes.len() - cursor - 4 < size + 4 { break; } // torn record body/checksum
            let end = cursor + 4 + size;
            let expected = u32::from_le_bytes(bytes[end..end+4].try_into()
                .map_err(|_| MailboxError::Corrupt)?);
            if crc32(&bytes[cursor..end]) != expected { return Err(MailboxError::Corrupt); }
            let record = &bytes[cursor+4..end];
            let kind = record[0];
            let epoch = u64::from_le_bytes(record[1..9].try_into()
                .map_err(|_| MailboxError::Corrupt)?);
            let id = u64::from_le_bytes(record[9..17].try_into()
                .map_err(|_| MailboxError::Corrupt)?);
            let key: [u8;16] = record[17..33].try_into()
                .map_err(|_| MailboxError::Corrupt)?;
            let plen = u16::from_le_bytes(record[33..35].try_into()
                .map_err(|_| MailboxError::Corrupt)?) as usize;
            if plen + MIN_BODY != size || epoch == 0
                || epoch < state.last_epoch || epoch > self.lease.epoch() {
                return Err(MailboxError::Corrupt);
            }
            match kind {
                1 => {
                    if key == [0;16] || plen == 0 || id != state.last_id.checked_add(1)
                        .ok_or(MailboxError::Exhausted)? ||
                        state.by_key.contains_key(&key) {
                        return Err(MailboxError::Corrupt);
                    }
                    let payload = record[35..].to_vec();
                    state.by_key.insert(key, (id, payload.clone()));
                    state.pending.insert(id, PendingMail {
                        id, admitted_epoch: epoch, key, payload,
                    });
                    state.last_id = id;
                }
                2 => {
                    if plen != 0 || key != [0;16] || id == 0 ||
                        state.pending.remove(&id).is_none() {
                        return Err(MailboxError::Corrupt);
                    }
                }
                _ => return Err(MailboxError::Corrupt),
            }
            state.last_epoch = epoch;
            cursor = end + 4;
            state.valid_end = cursor;
        }
        if state.pending.len() > self.max_pending { return Err(MailboxError::Full); }
        if state.valid_end != bytes.len() {
            // Only incomplete *trailing* frames are truncated. A complete
            // frame with invalid checksum/sequence/epoch fails CLOSED.
            let mut opts = OpenOptions::new();
            opts.write(true);
            #[cfg(unix)] {
                use std::os::unix::fs::OpenOptionsExt;
                opts.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
            }
            let output = opts.open(&self.wal)?;
            check_open_identity(&self.wal, &output)?;
            output.set_len(state.valid_end as u64)?;
            output.sync_all()?;
            File::open(&self.root)?.sync_all()?;
        }
        Ok(state)
    }

    fn write_frame(&self, kind: u8, id: u64, key: [u8;16],
        payload: &[u8], inject: Option<CrashPoint>) -> Result<(),MailboxError>
    {
        let size = MIN_BODY + payload.len();
        let mut frame = Vec::with_capacity(4 + size + 4);
        frame.extend_from_slice(&(size as u32).to_le_bytes());
        frame.push(kind);
        frame.extend_from_slice(&self.lease.epoch().to_le_bytes());
        frame.extend_from_slice(&id.to_le_bytes());
        frame.extend_from_slice(&key);
        frame.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        frame.extend_from_slice(payload);
        let checksum = crc32(&frame);
        frame.extend_from_slice(&checksum.to_le_bytes());
        let mut file = checked_append(&self.wal)?;
        if file.metadata()?.len().checked_add(frame.len() as u64)
            .map_or(true, |length| length > self.max_wal_bytes) {
            return Err(MailboxError::Full);
        }
        if inject == Some(CrashPoint::BeforeWrite) {
            return Err(MailboxError::CrashInjected);
        }
        if inject == Some(CrashPoint::TornLength) {
            file.write_all(&frame[..2])?;
            return Err(MailboxError::CrashInjected);
        }
        if inject == Some(CrashPoint::TornBody) {
            file.write_all(&frame[..frame.len()-2])?;
            return Err(MailboxError::CrashInjected);
        }
        file.write_all(&frame)?;
        if inject == Some(CrashPoint::BeforeSync) {
            return Err(MailboxError::CrashInjected);
        }
        file.sync_all()?;
        File::open(&self.root)?.sync_all()?;
        if inject == Some(CrashPoint::AfterSync) {
            return Err(MailboxError::CrashInjected);
        }
        Ok(())
    }

    fn enqueue_inner(&self, key: [u8;16], payload: &[u8],
        crash: Option<CrashPoint>) -> Result<u64,MailboxError> {
        if key == [0;16] { return Err(MailboxError::InvalidKey); }
        if payload.is_empty() || payload.len()>1024 { return Err(MailboxError::InvalidPayload); }
        self.fenced(|| {
            let state = self.scan_repair()?;
            if let Some((id, prior)) = state.by_key.get(&key) {
                if prior == payload { return Ok(*id); }
                return Err(MailboxError::DuplicateKeyConflict);
            }
            if state.pending.len() >= self.max_pending { return Err(MailboxError::Full); }
            // Under the same journal lock, reserve the new enqueue frame and
            // one ACK for every resulting pending message. A denial is neutral:
            // no new ID, ingress receipt or frame is committed.
            let pending_after = (state.pending.len() as u64) + 1;
            let required = (state.valid_end as u64)
                .checked_add(ACK_FRAME_BYTES + payload.len() as u64)
                .and_then(|n| n.checked_add(pending_after.checked_mul(ACK_FRAME_BYTES)?))
                .ok_or(MailboxError::Full)?;
            if required > self.max_wal_bytes { return Err(MailboxError::Full); }
            let id = state.last_id.checked_add(1).ok_or(MailboxError::Exhausted)?;
            self.write_frame(1,id,key,payload,crash)?;
            Ok(id)
        })
    }

    /// A stable ingress key + identical payload is idempotent even after a
    /// crash immediately after fsync but before the response is received.
    pub fn enqueue(&self, budget: &crate::supervisor_epoch::FencedTenantBudget,
        key: [u8;16], payload: &[u8]) -> Result<u64,MailboxError> {
        self.authorize(budget)?;
        self.enqueue_inner(key,payload,None)
    }

    fn acknowledge_inner(&self,id:u64,crash:Option<CrashPoint>)
        -> Result<(),MailboxError> {
        self.fenced(|| {
            let state = self.scan_repair()?;
            if !state.pending.contains_key(&id) { return Err(MailboxError::NotPending); }
            self.write_frame(2,id,[0;16],&[],crash)
        })
    }

    /// Acknowledge only after the host's application effect is safely
    /// committed. This WAL cannot atomically commit arbitrary external effects.
    pub fn acknowledge(&self, budget: &crate::supervisor_epoch::FencedTenantBudget,
        id:u64) -> Result<(),MailboxError> {
        self.authorize(budget)?;
        self.acknowledge_inner(id,None)
    }
    pub fn replay_unacknowledged(&self,
        budget: &crate::supervisor_epoch::FencedTenantBudget)
        -> Result<Vec<PendingMail>,MailboxError> {
        self.authorize(budget)?;
        self.fenced(|| Ok(self.scan_repair()?.pending.into_values().collect()))
    }
}

/// IEEE CRC32 detects accidental corruption; the protected root, OS locks
/// and signed supervisor permits provide the trust boundary, NOT this CRC.
fn crc32(input:&[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in input {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (if crc & 1 != 0 {0xedb88320} else {0});
        }
    }
    !crc
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum CrashPoint { BeforeWrite, TornLength, TornBody, BeforeSync, AfterSync }


#[cfg(all(test,unix))]
mod tests {
    use super::*;
    use crate::supervisor_epoch::FencedTenantBudget;
    use ed25519_dalek::{Signer,SigningKey};
    use std::sync::atomic::{AtomicU64,Ordering};
    static TEST_SEQ:AtomicU64=AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            use std::os::unix::fs::DirBuilderExt;
            let n=TEST_SEQ.fetch_add(1,Ordering::SeqCst);
            let path=std::env::temp_dir().join(
                format!("atto-mailbox-{}-{n}",std::process::id()));
            let mut dir=fs::DirBuilder::new();
            dir.mode(0o700);
            dir.create(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {let _=fs::remove_dir_all(&self.0);}
    }
    fn key(n:u64)->[u8;16] {
        let mut out=[0u8;16];out[..8].copy_from_slice(&n.to_le_bytes());
        out[8..].copy_from_slice(&(!n).to_le_bytes());out
    }
    fn signer()->SigningKey{SigningKey::from_bytes(&[5;32])}
    fn permit(actor:&str,generation:u64)->String {
        let text=format!("attoepoch1.epoch-a.Tenant_42.{actor}.{generation}.100.200");
        let signed=signer().sign(text.as_bytes());
        let mut hex=String::new();
        for value in signed.to_bytes(){hex.push_str(&format!("{value:02x}"));}
        format!("{text}.{hex}")
    }
    fn budget(root:&Path,generation:u64,actor:&str)
        ->(FencedTenantBudget,crate::ActorHandle)
    {
        let mut b=FencedTenantBudget::open_supervised(root,"Tenant_42",128,64,2,
            "epoch-a",signer().verifying_key().to_bytes()).unwrap();
        let handle=b.start_verified(actor,&permit(actor,generation),generation,150)
            .unwrap();
        (b,handle)
    }
    fn open(root:&Path,generation:u64,actor:&str)
        ->(FencedTenantBudget,crate::ActorHandle,DurableMailbox)
    {
        let (budget,actor_handle)=budget(root,generation,actor);
        let m=DurableMailbox::open_supervised(root,"Tenant_42",actor,
            &budget,&actor_handle,2048,MAX_WAL_CAP).unwrap();
        (budget,actor_handle,m)
    }

    #[test]
    fn signed_actor_handle_is_required_and_replay_is_deduplicated() {
        let root=Temp::new();
        let (budget,a,m)=open(&root.0,1,"actor-one");
        assert_eq!(m.enqueue(&budget,key(1),b"one"),Ok(1));
        assert_eq!(m.enqueue(&budget,key(1),b"one"),Ok(1));
        assert_eq!(m.enqueue(&budget,key(1),b"other"),Err(MailboxError::DuplicateKeyConflict));
        assert_eq!(m.enqueue(&budget,[0;16],b"bad"),Err(MailboxError::InvalidKey));
        assert_eq!(m.enqueue(&budget,key(2),b""),Err(MailboxError::InvalidPayload));
        assert_eq!(m.enqueue(&budget,key(2),&vec![1;1025]),Err(MailboxError::InvalidPayload));
        assert_eq!(m.enqueue(&budget,key(2),b"two"),Ok(2));
        let replay=m.replay_unacknowledged(&budget,).unwrap();
        assert_eq!(replay.iter().map(|m|m.id).collect::<Vec<_>>(),vec![1,2]);
        assert_eq!(replay[0].admitted_epoch, m.epoch());
        assert_eq!(m.acknowledge(&budget,1),Ok(()));
        assert_eq!(m.acknowledge(&budget,1),Err(MailboxError::NotPending));
        assert_eq!(m.replay_unacknowledged(&budget,).unwrap()[0].id,2);
        let (other_budget,other_actor)=self::budget(&root.0,2,"actor-two");
        // A freshly claimed supervisor epoch fences old owner before WAL I/O.
        assert_eq!(m.enqueue(&budget,key(3),b"blocked"),
            Err(MailboxError::Epoch(EpochError::StaleEpoch)));
        assert_eq!(budget.validate_active_actor(&a),
            Err(EpochError::StaleEpoch));
        assert_eq!(DurableMailbox::open_supervised(&root.0,"Tenant_42",
            "actor-one",&other_budget,&other_actor,2048,MAX_WAL_CAP)
            .err(),Some(MailboxError::InvalidActor));
        assert_eq!(DurableMailbox::open_supervised(&root.0,"Tenant_42",
            "actor-two",&other_budget,&other_actor,2048,MAX_WAL_CAP)
            .unwrap().replay_unacknowledged(&other_budget).unwrap().len(),0);
    }

    #[test]
    fn retiring_actor_in_current_epoch_revokes_all_mailbox_operations() {
        let root=Temp::new();
        let (mut budget, actor)=budget(&root.0,1,"actor-one");
        let mailbox=DurableMailbox::open_supervised(&root.0,"Tenant_42",
            "actor-one",&budget,&actor,16,4096).unwrap();
        mailbox.enqueue(&budget,key(1),b"admitted").unwrap();
        assert_eq!(budget.retire(&actor),Ok(0));
        let stale=MailboxError::Epoch(EpochError::Budget(crate::Denial::StaleHandle));
        assert_eq!(mailbox.enqueue(&budget,key(2),b"forbidden"),Err(stale.clone()));
        assert_eq!(mailbox.acknowledge(&budget,1),Err(stale.clone()));
        assert_eq!(mailbox.replay_unacknowledged(&budget),Err(stale));
    }

    #[test]
    fn recovery_replays_only_unacknowledged_and_fences_old_epoch() {
        let root=Temp::new();
        let (_old_budget,_old_actor,first)=open(&root.0,1,"actor-one");
        assert_eq!(first.enqueue(&_old_budget,key(1),b"persisted"),Ok(1));
        assert_eq!(first.enqueue(&_old_budget,key(2),b"acknowledged"),Ok(2));
        first.acknowledge(&_old_budget,2).unwrap();
        drop(first);
        let (_new_budget,_new_actor,restarted)=open(&root.0,2,"actor-one");
        let found=restarted.replay_unacknowledged(&_new_budget,).unwrap();
        assert_eq!(found.len(),1);
        assert_eq!(found[0].id,1);
        assert_eq!(found[0].payload,b"persisted");
        assert!(found[0].admitted_epoch<restarted.epoch());
        assert_eq!(restarted.enqueue(&_new_budget,key(1),b"persisted"),Ok(1));
        assert_eq!(restarted.enqueue(&_new_budget,key(3),b"next"),Ok(3));
        restarted.acknowledge(&_new_budget,1).unwrap();
        restarted.acknowledge(&_new_budget,3).unwrap();
        assert!(restarted.replay_unacknowledged(&_new_budget,).unwrap().is_empty());
    }

    #[test]
    fn crash_injection_torn_length_and_body_recover_but_full_corrupt_crc_fails_closed() {
        for stage in [CrashPoint::TornLength,CrashPoint::TornBody] {
            let root=Temp::new();
            let (_b,_a,m)=open(&root.0,1,"actor-one");
            m.enqueue(&_b,key(1),b"safe").unwrap();
            assert_eq!(m.enqueue_inner(key(2),b"partial",Some(stage)),
                Err(MailboxError::CrashInjected));
            drop(m);
            let (_b,_a,reopened)=open(&root.0,2,"actor-one");
            assert_eq!(reopened.replay_unacknowledged(&_b,).unwrap().len(),1);
            assert_eq!(reopened.enqueue(&_b,key(2),b"partial"),Ok(2));
            assert_eq!(reopened.replay_unacknowledged(&_b,).unwrap().len(),2);
        }
        let root=Temp::new();
        let (_b,_a,m)=open(&root.0,1,"actor-one");
        m.enqueue(&_b,key(1),b"safe").unwrap();
        // A *complete* frame with bad checksum MUST NOT be silently
        // truncated: corruption and a torn final write are distinct.
        let mut f=OpenOptions::new().read(true).write(true).open(&m.wal).unwrap();
        let last=f.metadata().unwrap().len()-1;
        use std::io::{Seek,SeekFrom};
        f.seek(SeekFrom::Start(last)).unwrap();
        f.write_all(&[0x42]).unwrap();f.sync_all().unwrap();
        assert_eq!(m.replay_unacknowledged(&_b,),Err(MailboxError::Corrupt));
    }

    #[test]
    fn ambiguous_before_and_after_sync_retries_remain_idempotent() {
        for point in [CrashPoint::BeforeWrite,CrashPoint::BeforeSync,CrashPoint::AfterSync] {
            let root=Temp::new();
            let (_b,_a,m)=open(&root.0,1,"actor-one");
            assert_eq!(m.enqueue_inner(key(7),b"idempotent",Some(point)),
                Err(MailboxError::CrashInjected));
            drop(m);
            let (_b,_a,next)=open(&root.0,2,"actor-one");
            assert_eq!(next.enqueue(&_b,key(7),b"idempotent"),Ok(1));
            assert_eq!(next.enqueue(&_b,key(7),b"idempotent"),Ok(1));
            assert_eq!(next.replay_unacknowledged(&_b,).unwrap().len(),1);
        }
    }

    #[test]
    fn durable_ack_unknown_outcome_must_never_erase_unacknowledged_mail() {
        let root=Temp::new();
        let (_b,_a,m)=open(&root.0,1,"actor-one");
        assert_eq!(m.enqueue(&_b,key(1),b"effect"),Ok(1));
        assert_eq!(m.acknowledge_inner(1,Some(CrashPoint::TornLength)),
            Err(MailboxError::CrashInjected));
        drop(m);
        let (_b,_a,after)=open(&root.0,2,"actor-one");
        assert_eq!(after.replay_unacknowledged(&_b,).unwrap().len(),1);
        assert_eq!(after.acknowledge(&_b,1),Ok(()));
        assert!(after.replay_unacknowledged(&_b,).unwrap().is_empty());
    }

    #[test]
    fn acknowledgement_crash_matrix_preserves_other_mail_and_idempotency() {
        for point in [CrashPoint::BeforeWrite, CrashPoint::TornLength,
            CrashPoint::TornBody, CrashPoint::BeforeSync, CrashPoint::AfterSync] {
            let root = Temp::new();
            let (old_budget, _old_actor, old) = open(&root.0, 1, "actor-one");
            assert_eq!(old.enqueue(&old_budget, key(1), b"effect"), Ok(1));
            assert_eq!(old.enqueue(&old_budget, key(2), b"unrelated"), Ok(2));
            assert_eq!(old.acknowledge_inner(1, Some(point)),
                Err(MailboxError::CrashInjected));

            let (new_budget, _new_actor, recovered) = open(&root.0, 2, "actor-one");
            assert_eq!(old.acknowledge(&old_budget, 2),
                Err(MailboxError::Epoch(EpochError::StaleEpoch)));
            let pending = recovered.replay_unacknowledged(&new_budget).unwrap();
            let ids: Vec<_> = pending.iter().map(|m| m.id).collect();
            match point {
                CrashPoint::BeforeWrite | CrashPoint::TornLength | CrashPoint::TornBody =>
                    assert_eq!(ids, vec![1, 2]),
                CrashPoint::AfterSync => assert_eq!(ids, vec![2]),
                // BeforeSync represents unknown durability, not proof of an
                // actual power failure. Either recovered outcome is legal.
                CrashPoint::BeforeSync => assert!(ids == vec![1, 2] || ids == vec![2]),
            }
            assert_eq!(pending.last().unwrap().payload, b"unrelated");
            assert_eq!(recovered.enqueue(&new_budget, key(1), b"effect"), Ok(1));
            if ids.contains(&1) {
                assert_eq!(recovered.acknowledge(&new_budget, 1), Ok(()));
            }
            assert_eq!(recovered.acknowledge(&new_budget, 1),
                Err(MailboxError::NotPending));
            assert_eq!(recovered.enqueue(&new_budget, key(3), b"fresh"), Ok(3));
            let pending = recovered.replay_unacknowledged(&new_budget).unwrap();
            assert_eq!(pending.iter().map(|m| m.id).collect::<Vec<_>>(), vec![2, 3]);
            assert_eq!(pending[0].payload, b"unrelated");
            assert_eq!(pending[1].payload, b"fresh");
        }
    }

    #[test]
    fn admission_reserves_all_pending_acknowledgements_at_exact_byte_boundary() {
        let root = Temp::new();
        let (budget, actor) = budget(&root.0, 1, "actor-one");
        let header_bytes = format!("{PREFIX}Tenant_42\nactor-one\n").len() as u64;
        let cap = header_bytes + 4 * ACK_FRAME_BYTES + 16;
        let m = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &budget, &actor, 3, cap).unwrap();
        assert_eq!(m.enqueue(&budget, key(1), b"12345678"), Ok(1));
        let before = fs::metadata(&m.wal).unwrap().len();
        assert_eq!(m.enqueue(&budget, key(2), b"123456789"), Err(MailboxError::Full));
        assert_eq!(fs::metadata(&m.wal).unwrap().len(), before);
        assert_eq!(m.enqueue(&budget, key(2), b"abcdefgh"), Ok(2));
        assert_eq!(m.enqueue(&budget, key(3), b"x"), Err(MailboxError::Full));
        assert_eq!(m.enqueue(&budget, key(1), b"12345678"), Ok(1));
        assert_eq!(m.acknowledge(&budget, 2), Ok(()));
        assert_eq!(m.acknowledge(&budget, 1), Ok(()));
        assert_eq!(fs::metadata(&m.wal).unwrap().len(), cap);
        assert!(m.replay_unacknowledged(&budget).unwrap().is_empty());
        assert_eq!(m.enqueue(&budget, key(2), b"abcdefgh"), Ok(2));
        assert_eq!(m.enqueue(&budget, key(3), b"x"), Err(MailboxError::Full));
    }

    #[test]
    fn reserved_ack_space_survives_torn_ack_and_same_cap_restart() {
        let root = Temp::new();
        let (old_budget, old_actor) = budget(&root.0, 1, "actor-one");
        let header_bytes = format!("{PREFIX}Tenant_42\nactor-one\n").len() as u64;
        let cap = header_bytes + 2 * ACK_FRAME_BYTES + 8;
        let old = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &old_budget, &old_actor, 2, cap).unwrap();
        assert_eq!(old.enqueue(&old_budget, key(1), b"12345678"), Ok(1));
        assert_eq!(old.acknowledge_inner(1, Some(CrashPoint::TornBody)),
            Err(MailboxError::CrashInjected));
        let (new_budget, new_actor) = self::budget(&root.0, 2, "actor-one");
        let next = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &new_budget, &new_actor, 2, cap).unwrap();
        assert_eq!(next.replay_unacknowledged(&new_budget).unwrap().len(), 1);
        assert_eq!(next.enqueue(&new_budget, key(1), b"12345678"), Ok(1));
        assert_eq!(next.acknowledge(&new_budget, 1), Ok(()));
        assert_eq!(fs::metadata(&next.wal).unwrap().len(), cap);
        assert!(next.replay_unacknowledged(&new_budget).unwrap().is_empty());
    }

    #[test]
    fn pending_cap_and_journal_growth_fail_closed() {
        let root=Temp::new();
        let (budget,actor)=budget(&root.0,1,"actor-one");
        let m=DurableMailbox::open_supervised(&root.0,"Tenant_42","actor-one",
            &budget,&actor,2,256).unwrap();
        m.enqueue(&budget,key(1),b"one").unwrap();
        m.enqueue(&budget,key(2),b"two").unwrap();
        assert_eq!(m.enqueue(&budget,key(3),b"three"),Err(MailboxError::Full));
        m.acknowledge(&budget,1).unwrap();
        // Journal has bounded bytes even though pending count now decreased.
        for i in 3..20 {
            let r=m.enqueue(&budget,key(i),b"next");
            if r==Err(MailboxError::Full){break;}
        }
        assert_eq!(m.enqueue(&budget,key(77),b"long"),Err(MailboxError::Full));
    }

    #[test]
    fn pathlike_actors_and_wal_symlinks_are_rejected() {
        use std::os::unix::fs::symlink;
        let root=Temp::new();
        let (budget,actor)=budget(&root.0,1,"actor-one");
        assert_eq!(DurableMailbox::open_supervised(&root.0,"Tenant_42",
            "../actor",&budget,&actor,2,4096).err(),
            Some(MailboxError::InvalidActor));
        let target=root.0.join("target-file");
        fs::write(&target,b"do not modify").unwrap();
        symlink(&target,root.0.join("Tenant_42.actor-one.mailbox-v1")).unwrap();
        assert_eq!(DurableMailbox::open_supervised(&root.0,"Tenant_42",
            "actor-one",&budget,&actor,2,4096).err(),
            Some(MailboxError::Epoch(EpochError::UnsafeRoot)));
        assert_eq!(fs::read(&target).unwrap(),b"do not modify");
    }

    #[test]
    fn concurrent_identical_keys_admit_one_durable_message_across_open_handles() {
        // Open separate WAL handles, not just threads sharing a local mutex:
        // the cross-descriptor lock must serialize the idempotency decision.
        let root = Temp::new();
        let (budget, actor) = budget(&root.0, 1, "actor-one");
        let left = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &budget, &actor, 32, 4096).unwrap();
        let right = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &budget, &actor, 32, 4096).unwrap();
        let (a, b) = std::thread::scope(|scope| {
            let a = scope.spawn(|| left.enqueue(&budget, key(88), b"identical"));
            let b = scope.spawn(|| right.enqueue(&budget, key(88), b"identical"));
            (a.join().unwrap(), b.join().unwrap())
        });
        assert_eq!(a, Ok(1));
        assert_eq!(b, Ok(1));
        let pending = left.replay_unacknowledged(&budget).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].payload, b"identical");
        assert_eq!(right.enqueue(&budget, key(88), b"changed"),
            Err(MailboxError::DuplicateKeyConflict));
    }

    #[test]
    fn concurrent_distinct_keys_allocate_unique_ids_without_lost_wal_frames() {
        let root = Temp::new();
        let (budget, actor) = budget(&root.0, 1, "actor-one");
        let wal = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &budget, &actor, 32, 4096).unwrap();
        let ids = std::thread::scope(|scope| {
            let jobs: Vec<_> = (1..=12u64).map(|i| {
                let b = &budget;
                let m = &wal;
                scope.spawn(move || m.enqueue(b, key(i), b"one"))
            }).collect();
            jobs.into_iter().map(|job| job.join().unwrap().unwrap())
                .collect::<Vec<u64>>()
        });
        let unique: std::collections::BTreeSet<_> = ids.iter().copied().collect();
        assert_eq!(unique.len(), 12);
        assert_eq!(unique.iter().copied().collect::<Vec<_>>(),
            (1..=12u64).collect::<Vec<_>>());
        let pending = wal.replay_unacknowledged(&budget).unwrap();
        assert_eq!(pending.len(), 12);
        assert_eq!(pending.iter().map(|mail| mail.id).collect::<Vec<_>>(),
            (1..=12u64).collect::<Vec<_>>());
    }

    #[test]
    fn concurrent_acknowledgement_is_single_commit_and_restart_preserves_receipt() {
        let root = Temp::new();
        let (budget, actor) = budget(&root.0, 1, "actor-one");
        let left = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &budget, &actor, 32, 4096).unwrap();
        let right = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &budget, &actor, 32, 4096).unwrap();
        assert_eq!(left.enqueue(&budget, key(1), b"processed"), Ok(1));
        assert_eq!(left.enqueue(&budget, key(2), b"survivor"), Ok(2));

        let barrier = std::sync::Barrier::new(2);
        let (a, b) = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                barrier.wait();
                left.acknowledge(&budget, 1)
            });
            let b = scope.spawn(|| {
                barrier.wait();
                right.acknowledge(&budget, 1)
            });
            (a.join().unwrap(), b.join().unwrap())
        });
        assert!(matches!((a, b),
            (Ok(()), Err(MailboxError::NotPending)) |
            (Err(MailboxError::NotPending), Ok(()))));
        assert_eq!(right.enqueue(&budget, key(1), b"processed"), Ok(1));
        let pending = left.replay_unacknowledged(&budget).unwrap();
        assert_eq!(pending.iter().map(|m| m.id).collect::<Vec<_>>(), vec![2]);
        drop(right);

        let (new_budget, _new_actor, restarted) = open(&root.0, 2, "actor-one");
        assert_eq!(left.acknowledge(&budget, 2),
            Err(MailboxError::Epoch(EpochError::StaleEpoch)));
        assert_eq!(restarted.enqueue(&new_budget, key(1), b"processed"), Ok(1));
        assert_eq!(restarted.acknowledge(&new_budget, 1), Err(MailboxError::NotPending));
        assert_eq!(restarted.enqueue(&new_budget, key(3), b"new"), Ok(3));
        let pending = restarted.replay_unacknowledged(&new_budget).unwrap();
        assert_eq!(pending.iter().map(|m| m.id).collect::<Vec<_>>(), vec![2, 3]);
        assert_eq!(pending[0].payload, b"survivor");
        assert_eq!(pending[1].payload, b"new");
    }

    #[test]
    fn acknowledgement_and_new_admission_at_capacity_are_linearizable() {
        let root = Temp::new();
        let (budget, actor) = budget(&root.0, 1, "actor-one");
        let left = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &budget, &actor, 1, 4096).unwrap();
        let right = DurableMailbox::open_supervised(&root.0, "Tenant_42",
            "actor-one", &budget, &actor, 1, 4096).unwrap();
        assert_eq!(left.enqueue(&budget, key(1), b"first"), Ok(1));
        let barrier = std::sync::Barrier::new(2);
        let (ack, admit) = std::thread::scope(|scope| {
            let ack = scope.spawn(|| {
                barrier.wait();
                left.acknowledge(&budget, 1)
            });
            let admit = scope.spawn(|| {
                barrier.wait();
                right.enqueue(&budget, key(2), b"next")
            });
            (ack.join().unwrap(), admit.join().unwrap())
        });
        assert_eq!(ack, Ok(()));
        // Both serializations are legal; the identical retry must converge.
        assert!(matches!(admit, Ok(2) | Err(MailboxError::Full)));
        assert_eq!(right.enqueue(&budget, key(2), b"next"), Ok(2));
        assert_eq!(right.enqueue(&budget, key(1), b"first"), Ok(1));
        let pending = left.replay_unacknowledged(&budget).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, 2);
        assert_eq!(pending[0].payload, b"next");
        assert_eq!(left.acknowledge(&budget, 2), Ok(()));
        assert!(right.replay_unacknowledged(&budget).unwrap().is_empty());
        assert_eq!(right.enqueue(&budget, key(3), b"third"), Ok(3));
    }

    #[test]
    fn thousand_signed_supervisor_epochs_keep_replay_and_sibling_mail_consistent() {
        let root=Temp::new();
        let mut prior_epoch=0u64;
        let mut prior_a=0u64;
        for generation in 1..=1000u64 {
            let mut b=FencedTenantBudget::open_supervised(&root.0,
                "Tenant_42",128,64,2,"epoch-a",
                signer().verifying_key().to_bytes()).unwrap();
            let a=b.start_verified("actor-one",&permit("actor-one",generation),
                generation,150).unwrap();
            let sibling=b.start_verified("actor-two",&permit("actor-two",generation),
                generation,150).unwrap();
            let ma=DurableMailbox::open_supervised(&root.0,"Tenant_42","actor-one",
                &b,&a,2048,MAX_WAL_CAP).unwrap();
            let mb=DurableMailbox::open_supervised(&root.0,"Tenant_42","actor-two",
                &b,&sibling,2048,MAX_WAL_CAP).unwrap();
            assert!(ma.epoch()>prior_epoch);
            prior_epoch=ma.epoch();
            if prior_a!=0 {ma.acknowledge(&b,prior_a).unwrap();}
            prior_a=ma.enqueue(&b,key(generation),b"actor restart").unwrap();
            assert_eq!(ma.replay_unacknowledged(&b,).unwrap().len(),1);
            let sibling_id=mb.enqueue(&b,key(generation),b"sibling").unwrap();
            mb.acknowledge(&b,sibling_id).unwrap();
            assert!(mb.replay_unacknowledged(&b,).unwrap().is_empty());
        }
        let (_b,_a,last)=open(&root.0,1001,"actor-one");
        assert_eq!(last.replay_unacknowledged(&_b,).unwrap().len(),1);
        assert_eq!(last.replay_unacknowledged(&_b,).unwrap()[0].id,1000);
    }
}
