//! Host-reference durable supervisor epoch fencing.
//!
//! A trusted operator must supply an exclusive, protected on-disk directory.
//! Epochs are append-only, strictly sequential and fsynced before publication.
//! Shared/exclusive advisory OS file locks serialize epoch changes with each
//! fenced budget operation across cooperating processes. No raw file handles,
//! filenames or epoch values supplied by a guest are accepted as authority.
//!
//! Important limits: this is a *trusted single-machine* reference, NOT
//! Byzantine storage protection, hardware attestation, distributed consensus,
//! proof against a privileged host operator, or OS-native actor heap isolation.
//! A true multi-machine cluster needs independently anchored monotonic epochs
//! and remote fencing at every stateful downstream consumer.
use crate::{ActorHandle, Denial, Ref32, TenantBudget};
use ed25519_dalek::{Signature,VerifyingKey};
use fs2::FileExt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};

const MAX_JOURNAL_BYTES: u64 = 1024 * 1024;
const MAGIC: &[u8] = b"ATTO-SUPERVISOR-EPOCH-v1\n";
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum EpochError {
    BadTenant, UnsafeRoot, CorruptJournal, MissingAnchor,
    Capacity, ConcurrentChange, StaleEpoch, Io, Budget(Denial),
    SupervisorRequired, InvalidPermit, StaleGeneration, NotYetValid, Expired, Busy,
}
impl From<std::io::Error> for EpochError {
    fn from(_:std::io::Error)->Self{Self::Io}
}

#[cfg(unix)]
pub(crate) fn root_secure(root:&Path)->Result<(),EpochError>{
    use std::os::unix::fs::PermissionsExt;
    let m=fs::symlink_metadata(root).map_err(|_|EpochError::UnsafeRoot)?;
    if !m.file_type().is_dir() || m.permissions().mode() & 0o077!=0 {
        return Err(EpochError::UnsafeRoot);
    }
    Ok(())
}
#[cfg(not(unix))]
pub(crate) fn root_secure(_root:&Path)->Result<(),EpochError>{
    // A directory being present does not establish trusted Windows ACLs.
    // Fail closed until a dedicated ACL/canonical-handle implementation is
    // verified; never silently offer weaker tenant fencing on Windows.
    Err(EpochError::UnsafeRoot)
}
pub(crate) fn safe_regular_file(path:&Path)->Result<(),EpochError>{
    let metadata=fs::symlink_metadata(path).map_err(|_|EpochError::MissingAnchor)?;
    if !metadata.file_type().is_file() {return Err(EpochError::UnsafeRoot);}
    #[cfg(unix)]{
        use std::os::unix::fs::{MetadataExt,PermissionsExt};
        if metadata.nlink()!=1 || metadata.permissions().mode() & 0o077!=0 {
            return Err(EpochError::UnsafeRoot);
        }
    }
    Ok(())
}
fn valid_tenant(s:&str)->bool {
    let b=s.as_bytes();
    (1..=128).contains(&b.len()) && b[0].is_ascii_alphanumeric()
       && b.iter().all(|x| x.is_ascii_alphanumeric()||*x==b'_'||*x==b'-')
}
pub(crate) fn create_private(path:&Path,content:&[u8])->Result<(),EpochError>{
    let mut opts=OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    }
    let mut file=opts.open(path)?;
    check_open_identity(path,&file)?;
    file.write_all(content)?;
    file.sync_all()?;
    safe_regular_file(path)?;
    Ok(())
}
pub(crate) fn check_open_identity(path:&Path,file:&File)->Result<(),EpochError>{
    safe_regular_file(path)?;
    #[cfg(unix)] {
        use std::os::unix::fs::MetadataExt;
        let held=file.metadata()?;
        let visible=fs::symlink_metadata(path)?;
        if held.dev()!=visible.dev()||held.ino()!=visible.ino()
            ||held.nlink()!=1 {return Err(EpochError::ConcurrentChange);}
    }
    Ok(())
}
pub(crate) fn checked_read(path:&Path)->Result<File,EpochError>{
    let mut opts=OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    }
    let file=opts.open(path)?;
    check_open_identity(path,&file)?;
    Ok(file)
}
pub(crate) fn checked_append(path:&Path)->Result<File,EpochError>{
    let mut opts=OpenOptions::new();
    opts.append(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    }
    let file=opts.open(path)?;
    check_open_identity(path,&file)?;
    Ok(file)
}
pub(crate) fn open_lock(path:&Path)->Result<File,EpochError>{
    // symlink_metadata sees dangling symlinks too; Path::exists does not.
    match fs::symlink_metadata(path) {
        Ok(_)=>safe_regular_file(path)?,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>(),
        Err(_)=>return Err(EpochError::UnsafeRoot),
    }
    let mut opts=OpenOptions::new();
    opts.read(true).write(true).create(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    }
    let file=opts.open(path)?;
    check_open_identity(path,&file)?;
    Ok(file)
}
/// RAII unlock also covers panic unwinding, unlike a manual unlock after
/// invoking potentially failing user code.
struct Locked<'a> {
    file:&'a File,
    _local:MutexGuard<'a,()>,
}
impl Drop for Locked<'_> {
    fn drop(&mut self){let _=FileExt::unlock(self.file);}
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SupervisorLease {
    tenant:String,
    epoch:u64,
}
impl SupervisorLease {
    pub fn epoch(&self)->u64 {self.epoch}
}
pub struct LocalEpochAuthority {
    root:PathBuf,
    tenant:String,
    marker:PathBuf,
    journal:PathBuf,
    lock:File,
    local:Mutex<()>,
}
impl LocalEpochAuthority {
    /// Only an authorized host operator may choose the root. Root must be a
    /// mode-0700 directory on Unix. Never provide a guest-controlled root or
    /// allow an untrusted process to rename/replace parents.
    pub fn open(root:&Path,tenant:&str)->Result<Self,EpochError>{
        if !valid_tenant(tenant){return Err(EpochError::BadTenant);}
        root_secure(root)?;
        let marker=root.join(format!("{tenant}.epoch-anchor"));
        let journal=root.join(format!("{tenant}.epochs"));
        let lock_path=root.join(format!("{tenant}.lock"));
        let lock=open_lock(&lock_path)?;
        Ok(Self{root:root.into(),tenant:tenant.into(),marker,journal,
            lock,local:Mutex::new(())})
    }
    fn lock(&self,exclusive:bool)->Result<Locked<'_>,EpochError>{
        let local=self.local.lock().map_err(|_|EpochError::Io)?;
        root_secure(&self.root)?;
        if exclusive{FileExt::lock_exclusive(&self.lock)?;}
        else{FileExt::lock_shared(&self.lock)?;}
        Ok(Locked{file:&self.lock,_local:local})
    }
    /// Nonblocking read-side epoch admission for runtime carrier dispatch.
    /// The control plane retains the blocking/exclusive APIs for claims.
    fn try_lock_shared(&self)->Result<Locked<'_>,EpochError>{
        let local=self.local.try_lock().map_err(|e|match e{
            TryLockError::WouldBlock=>EpochError::Busy,
            TryLockError::Poisoned(_)=>EpochError::Io,
        })?;
        root_secure(&self.root)?;
        FileExt::try_lock_shared(&self.lock).map_err(|e|{
            if e.kind()==std::io::ErrorKind::WouldBlock {
                EpochError::Busy
            } else {
                EpochError::Io
            }
        })?;
        Ok(Locked{file:&self.lock,_local:local})
    }
    fn initialize_if_empty(&self)->Result<(),EpochError>{
        let anchor_exists=self.marker.exists();
        let journal_exists=self.journal.exists();
        if anchor_exists!=journal_exists {return Err(EpochError::MissingAnchor);}
        if !anchor_exists {
            // Marker first, journal second: a crash between them fails
            // closed on recovery; never silently reset an existing epoch.
            create_private(&self.marker,MAGIC)?;
            create_private(&self.journal,b"0\n")?;
            File::open(&self.root)?.sync_all()?;
        }
        Ok(())
    }
    fn read_head(&self)->Result<u64,EpochError>{
        safe_regular_file(&self.marker)?;
        safe_regular_file(&self.journal)?;
        let mut m=Vec::new();
        checked_read(&self.marker)?.take(MAGIC.len() as u64+1)
            .read_to_end(&mut m)?;
        if m!=MAGIC {return Err(EpochError::CorruptJournal);}
        let file=checked_read(&self.journal)?;
        if file.metadata()?.len()>MAX_JOURNAL_BYTES{return Err(EpochError::Capacity);}
        let mut raw=Vec::new();file.take(MAX_JOURNAL_BYTES+1).read_to_end(&mut raw)?;
        if raw.len() as u64>MAX_JOURNAL_BYTES{return Err(EpochError::Capacity);}
        if !raw.starts_with(b"0\n")||!raw.ends_with(b"\n") {
            return Err(EpochError::CorruptJournal);
        }
        let mut prev=0u64;
        for (i,line) in raw.split(|c|*c==b'\n').enumerate(){
            if i==0 {
                if line!=b"0" {return Err(EpochError::CorruptJournal);}
            } else if line.is_empty() {
                if i!=raw.split(|c|*c==b'\n').count()-1 {
                    return Err(EpochError::CorruptJournal);
                }
            } else {
                if line.len()>20||line[0]==b'0'||!line.iter().all(u8::is_ascii_digit) {
                    return Err(EpochError::CorruptJournal);
                }
                let number=std::str::from_utf8(line).map_err(|_|EpochError::CorruptJournal)?
                    .parse::<u64>().map_err(|_|EpochError::CorruptJournal)?;
                if number!=prev.checked_add(1).ok_or(EpochError::Capacity)?{
                    return Err(EpochError::CorruptJournal);
                }
                prev=number;
            }
        }
        Ok(prev)
    }
    /// Advance durable generation. Never issue a lease before journal and
    /// directory sync succeeds. A competing old owner will fail its next
    /// fenced operation after this exclusive lock is released.
    pub fn claim_next(&self)->Result<SupervisorLease,EpochError>{
        let _guard=self.lock(true)?;
        self.initialize_if_empty()?;
        let current=self.read_head()?;
        let next=current.checked_add(1).ok_or(EpochError::Capacity)?;
        let line=format!("{next}\n");
        let mut out=checked_append(&self.journal)?;
        let size=out.metadata()?.len();
        if size.checked_add(line.len() as u64).map_or(true,|x|x>MAX_JOURNAL_BYTES){
            return Err(EpochError::Capacity);
        }
        out.write_all(line.as_bytes())?;
        out.sync_all()?;
        File::open(&self.root)?.sync_all()?;
        Ok(SupervisorLease{tenant:self.tenant.clone(),epoch:next})
    }
    /// Hold a shared OS lock *throughout* the budget mutation, preventing a
    /// cooperating new supervisor from superseding this epoch mid-operation.
    /// Fails with Busy rather than parking a reusable carrier on another
    /// supervisor's epoch lock. The closure must remain short and host-only.
    pub fn try_with_current<T>(&self,lease:&SupervisorLease,
        operation:impl FnOnce()->T)->Result<T,EpochError>{
        let _guard=self.try_lock_shared()?;
        if lease.tenant!=self.tenant {return Err(EpochError::StaleEpoch);}
        if self.read_head()?!=lease.epoch {return Err(EpochError::StaleEpoch);}
        Ok(operation())
    }
    pub fn with_current<T>(&self,lease:&SupervisorLease,
        operation:impl FnOnce()->T)->Result<T,EpochError>{
        let _guard=self.lock(false)?;
        if lease.tenant!=self.tenant {return Err(EpochError::StaleEpoch);}
        let current=self.read_head()?;
        if current!=lease.epoch {return Err(EpochError::StaleEpoch);}
        Ok(operation())
    }
}

const MAX_PERMIT_BYTES:usize=512;
const MAX_PERMIT_TTL:u64=600;
fn valid_permit_key_id(s:&str)->bool{
    let b=s.as_bytes();
    (3..=32).contains(&b.len())&&b[0].is_ascii_lowercase()&&
    b.iter().all(|x|x.is_ascii_lowercase()||x.is_ascii_digit()||*x==b'-')&&!s.ends_with('-')
}
fn permit_number(s:&str)->Result<u64,EpochError>{
    if s.is_empty()||s.len()>20||!s.bytes().all(|b|b.is_ascii_digit()){
        return Err(EpochError::InvalidPermit);
    }
    let n=s.parse::<u64>().map_err(|_|EpochError::InvalidPermit)?;
    if n.to_string()!=s{return Err(EpochError::InvalidPermit);}Ok(n)
}
fn permit_signature(s:&str)->Result<Signature,EpochError>{
    if s.len()!=128{return Err(EpochError::InvalidPermit);}
    let mut bytes=[0u8;64];let input=s.as_bytes();
    for i in 0..64{
        let nibble=|b:u8|match b{b'0'..=b'9'=>Some(b-b'0'),b'a'..=b'f'=>Some(b-b'a'+10),_=>None};
        bytes[i]=(nibble(input[i*2]).ok_or(EpochError::InvalidPermit)?<<4)|
            nibble(input[i*2+1]).ok_or(EpochError::InvalidPermit)?;
    }
    Ok(Signature::from_bytes(&bytes))
}
struct PermitTrust{kid:String,key:VerifyingKey}
impl PermitTrust{
    fn new(kid:&str,key:[u8;32])->Result<Self,EpochError>{
        if !valid_permit_key_id(kid){return Err(EpochError::InvalidPermit);}
        let key=VerifyingKey::from_bytes(&key).map_err(|_|EpochError::InvalidPermit)?;
        Ok(Self{kid:kid.into(),key})
    }
    fn verify(&self,raw:&str,tenant:&str,actor:&str,generation:u64,now:u64)
        ->Result<(),EpochError>{
        if raw.len()>MAX_PERMIT_BYTES||!raw.is_ascii(){return Err(EpochError::InvalidPermit);}
        let fields:Vec<&str>=raw.split('.').collect();
        if fields.len()!=8||fields[0]!="attoepoch1"||fields[1]!=self.kid||
           fields[2]!=tenant||fields[3]!=actor{return Err(EpochError::InvalidPermit);}
        let tag=permit_signature(fields[7])?;
        let payload=raw.rsplit_once('.').ok_or(EpochError::InvalidPermit)?.0;
        self.key.verify_strict(payload.as_bytes(),&tag).map_err(|_|EpochError::InvalidPermit)?;
        let signed_generation=permit_number(fields[4])?;
        if signed_generation==0||signed_generation!=generation{return Err(EpochError::StaleGeneration);}
        let from=permit_number(fields[5])?;let until=permit_number(fields[6])?;
        if from>=until||until-from>MAX_PERMIT_TTL{return Err(EpochError::InvalidPermit);}
        if now<from{return Err(EpochError::NotYetValid);}
        if now>=until{return Err(EpochError::Expired);}
        Ok(())
    }
}

pub struct FencedTenantBudget {
    inner:TenantBudget,
    authority:LocalEpochAuthority,
    lease:SupervisorLease,
    permit_trust:Option<PermitTrust>,
}
impl FencedTenantBudget {
    pub fn open(root:&Path,tenant:&str,max_total:u64,
        max_actor:u64,max_actors:usize)->Result<Self,EpochError>{
        let inner=TenantBudget::new(tenant,max_total,max_actor,max_actors)
            .map_err(EpochError::Budget)?;
        let authority=LocalEpochAuthority::open(root,tenant)?;
        let lease=authority.claim_next()?;
        Ok(Self{inner,authority,lease,permit_trust:None})
    }
    pub fn open_supervised(root:&Path,tenant:&str,max_total:u64,max_actor:u64,
        max_actors:usize,kid:&str,trusted_key:[u8;32])->Result<Self,EpochError>{
        let trust=PermitTrust::new(kid,trusted_key)?;
        let mut budget=Self::open(root,tenant,max_total,max_actor,max_actors)?;
        budget.permit_trust=Some(trust);
        Ok(budget)
    }
    pub fn supervisor_epoch(&self)->u64 {self.lease.epoch()}
    /// Internal handoff to the mailbox only after the signed-supervisor
    /// actor handle has been admitted in THIS budget and protected root.
    pub(crate) fn mailbox_lease(&self, root:&Path,
        tenant:&str,actor:&ActorHandle)->Result<SupervisorLease,EpochError>{
        self.require_signed_supervised()?;
        self.validate_active_actor(actor)?;
        if self.authority.root != root || self.inner.tenant != tenant ||
           actor.tenant != tenant { return Err(EpochError::InvalidPermit); }
        Ok(self.lease.clone())
    }
    pub fn start(&mut self,actor:&str)->Result<ActorHandle,EpochError>{
        if self.permit_trust.is_some(){return Err(EpochError::SupervisorRequired);}
        self.authority.with_current(&self.lease,||self.inner.start(actor))?
            .map_err(EpochError::Budget)
    }
    /// expected_generation MUST come from the independently authenticated
    /// durable-object snapshot, never from caller-controlled token fields.
    pub fn start_verified(&mut self,actor:&str,permit:&str,
        expected_generation:u64,trusted_now:u64)->Result<ActorHandle,EpochError>{
        let trust=self.permit_trust.as_ref().ok_or(EpochError::SupervisorRequired)?;
        trust.verify(permit,&self.inner.tenant,actor,expected_generation,trusted_now)?;
        self.authority.with_current(&self.lease,||
            self.inner.start_at_generation(actor,expected_generation))?
            .map_err(EpochError::Budget)
    }
    pub fn allocate(&mut self,actor:&ActorHandle,bytes:u64)->Result<Ref32,EpochError>{
        self.authority.with_current(&self.lease,||self.inner.allocate(actor,bytes))?
            .map_err(EpochError::Budget)
    }
    pub fn retire(&mut self,actor:&ActorHandle)->Result<u64,EpochError>{
        self.authority.with_current(&self.lease,||self.inner.retire(actor))?
            .map_err(EpochError::Budget)
    }
    /// Require that activation was explicitly configured for signed,
    /// supervisor-issued permits; legacy unsupervised mode is not sufficient
    /// authority for shared-region admission.
    pub fn require_signed_supervised(&self)->Result<(),EpochError>{
        if self.permit_trust.is_none(){return Err(EpochError::SupervisorRequired);}
        self.validate_current_epoch()
    }
    /// Short, epoch-fenced proof that an opaque actor handle remains live.
    /// Use only at trusted scheduler admission. It does not prove quiescence
    /// or allow returning a guest pointer across the supervisor file lock.
    pub fn validate_active_actor(&self,actor:&ActorHandle)->Result<(),EpochError>{
        self.authority.with_current(&self.lease,||
            self.inner.validate_active_actor(actor))?.map_err(EpochError::Budget)
    }
    /// Check the durable supervisor epoch before granting new state permits.
    pub fn validate_current_epoch(&self)->Result<(),EpochError>{
        self.authority.with_current(&self.lease,||())
    }
    /// Carrier-safe preflight; Busy asks the scheduler to retry later.
    pub fn try_validate_active_actor(&self,actor:&ActorHandle)->Result<(),EpochError>{
        self.authority.try_with_current(&self.lease,||
            self.inner.validate_active_actor(actor))?.map_err(EpochError::Budget)
    }
    pub fn try_validate_current_epoch(&self)->Result<(),EpochError>{
        self.authority.try_with_current(&self.lease,||())
    }
    pub fn charged_bytes(&self)->Result<u64,EpochError>{
        self.authority.with_current(&self.lease,||self.inner.charged_bytes())
    }
}

#[cfg(all(test,unix))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64,Ordering};
    static TEMP_SEQ:AtomicU64=AtomicU64::new(0);
    struct TempDir(PathBuf);
    impl TempDir {
        fn new()->Self {
            let n=TEMP_SEQ.fetch_add(1,Ordering::SeqCst);
            let path=std::env::temp_dir().join(
                format!("atto-epoch-test-{}-{n}",std::process::id()));
            #[cfg(unix)]{
                use std::os::unix::fs::DirBuilderExt;
                let mut b=fs::DirBuilder::new();b.mode(0o700);
                b.create(&path).unwrap();
            }
            #[cfg(not(unix))]{fs::create_dir(&path).unwrap();}
            Self(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}
    }
    #[test] fn durable_restart_advances_epoch_and_fences_old_owner() {
        let root=TempDir::new();
        let mut first=FencedTenantBudget::open(&root.0,"Tenant_42",64,32,1).unwrap();
        let old=first.start("actor-a").unwrap();
        assert_eq!(first.allocate(&old,8),Ok(Ref32(1)));
        let mut restarted=FencedTenantBudget::open(&root.0,"Tenant_42",64,32,1).unwrap();
        let fresh=restarted.start("actor-a").unwrap();
        assert_eq!(restarted.supervisor_epoch(),first.supervisor_epoch()+1);
        assert_eq!(first.allocate(&old,8),Err(EpochError::StaleEpoch));
        assert_eq!(first.retire(&old),Err(EpochError::StaleEpoch));
        assert_eq!(first.charged_bytes(),Err(EpochError::StaleEpoch));
        assert_eq!(restarted.allocate(&fresh,8),Ok(Ref32(1)));
        assert_eq!(restarted.charged_bytes(),Ok(8));
    }
    #[test] fn reopening_trusted_root_recovers_persisted_highwater() {
        let root=TempDir::new();
        let first={
            let owner=LocalEpochAuthority::open(&root.0,"tenant-a").unwrap();
            owner.claim_next().unwrap()
        };
        let reopened=LocalEpochAuthority::open(&root.0,"tenant-a").unwrap();
        let next=reopened.claim_next().unwrap();
        assert_eq!(next.epoch(),first.epoch()+1);
        assert_eq!(reopened.with_current(&first,||42),Err(EpochError::StaleEpoch));
        assert_eq!(reopened.with_current(&next,||42),Ok(42));
    }
    #[test] fn one_tenant_cannot_use_a_different_tenant_lease() {
        let root=TempDir::new();
        let a=LocalEpochAuthority::open(&root.0,"Tenant_42").unwrap();
        let b=LocalEpochAuthority::open(&root.0,"tenant_42").unwrap();
        let la=a.claim_next().unwrap();let lb=b.claim_next().unwrap();
        assert_eq!(a.with_current(&lb,||1),Err(EpochError::StaleEpoch));
        assert_eq!(b.with_current(&la,||1),Err(EpochError::StaleEpoch));
        assert_eq!(a.with_current(&la,||1),Ok(1));
    }
    #[test] fn corruption_gap_truncation_and_deleted_anchor_fail_closed() {
        for invalid in ["0\n2\n","0\n1\n1\n","0\n1","0\n01\n"] {
            let root=TempDir::new();
            let a=LocalEpochAuthority::open(&root.0,"tenant-a").unwrap();
            a.claim_next().unwrap();
            fs::write(root.0.join("tenant-a.epochs"),invalid).unwrap();
            assert_eq!(a.claim_next(),Err(EpochError::CorruptJournal));
        }
        let root=TempDir::new();
        let a=LocalEpochAuthority::open(&root.0,"tenant-a").unwrap();
        a.claim_next().unwrap();
        fs::remove_file(root.0.join("tenant-a.epoch-anchor")).unwrap();
        assert_eq!(a.claim_next(),Err(EpochError::MissingAnchor));
    }
    #[test] fn fail_closed_on_missing_journal_after_initialization() {
        let root=TempDir::new();
        let a=LocalEpochAuthority::open(&root.0,"tenant-a").unwrap();
        a.claim_next().unwrap();
        fs::remove_file(root.0.join("tenant-a.epochs")).unwrap();
        assert_eq!(a.claim_next(),Err(EpochError::MissingAnchor));
    }
    #[test] fn rejected_lease_does_not_invoke_mutation() {
        let root=TempDir::new();
        let a=LocalEpochAuthority::open(&root.0,"tenant-a").unwrap();
        let stale=a.claim_next().unwrap();
        a.claim_next().unwrap();
        let invoked=std::cell::Cell::new(false);
        let rejected=a.with_current(&stale,||invoked.set(true));
        assert_eq!(rejected,Err(EpochError::StaleEpoch));
        assert!(!invoked.get());
    }
    #[cfg(unix)]
    #[test] fn root_symlink_and_world_writable_directory_are_denied() {
        use std::os::unix::fs::{symlink,PermissionsExt};
        let root=TempDir::new();
        let link=root.0.with_extension("link");
        symlink(&root.0,&link).unwrap();
        assert!(matches!(LocalEpochAuthority::open(&link,"tenant-a"),
            Err(EpochError::UnsafeRoot)));
        fs::remove_file(link).unwrap();
        fs::set_permissions(&root.0,fs::Permissions::from_mode(0o777)).unwrap();
        assert!(matches!(LocalEpochAuthority::open(&root.0,"tenant-a"),
            Err(EpochError::UnsafeRoot)));
    }
    #[cfg(unix)]
    #[test] fn journal_symlink_or_hardlink_is_never_followed() {
        use std::os::unix::fs::symlink;
        let root=TempDir::new();
        let a=LocalEpochAuthority::open(&root.0,"tenant-a").unwrap();
        a.claim_next().unwrap();
        let path=root.0.join("tenant-a.epochs");
        let saved=root.0.join("real-journal");
        fs::rename(&path,&saved).unwrap();
        symlink(&saved,&path).unwrap();
        assert!(matches!(a.claim_next(),Err(EpochError::UnsafeRoot)|Err(EpochError::Io)));
        fs::remove_file(&path).unwrap();
        fs::rename(&saved,&path).unwrap();
        let alias=root.0.join("hardlink");
        fs::hard_link(&path,&alias).unwrap();
        assert!(matches!(a.claim_next(),Err(EpochError::UnsafeRoot)
            |Err(EpochError::ConcurrentChange)));
    }
    #[cfg(unix)]
    #[test] fn dangling_symlink_lock_path_cannot_create_external_target() {
        use std::os::unix::fs::symlink;
        let root=TempDir::new();
        let outside=root.0.join("outside-never-created");
        symlink(&outside,root.0.join("tenant-a.lock")).unwrap();
        assert!(matches!(LocalEpochAuthority::open(&root.0,"tenant-a"),
            Err(EpochError::UnsafeRoot)|Err(EpochError::Io)));
        assert!(!outside.exists());
    }
    #[test] fn invalid_tenant_is_not_interpreted_as_disk_path() {
        let root=TempDir::new();
        for s in ["","../tenant","tenant/a"," tenant","ténant"] {
            assert!(matches!(LocalEpochAuthority::open(&root.0,s),
                Err(EpochError::BadTenant)));
        }
    }
}


#[cfg(all(test,unix))]
mod canonical_signed_admission_tests{
    use super::*;
    use ed25519_dalek::{SigningKey,Signer,Signature};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64,Ordering};
    static NEXT:AtomicU64=AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp{
        fn new()->Self{
            let n=NEXT.fetch_add(1,Ordering::Relaxed);
            let p=std::env::temp_dir().join(format!("atto-canonical-admission-{}-{n}",std::process::id()));
            use std::os::unix::fs::DirBuilderExt;
            let mut b=fs::DirBuilder::new();b.mode(0o700);b.create(&p).unwrap();Self(p)
        }
    }
    impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn signing_key()->SigningKey{SigningKey::from_bytes(&[5;32])}
    fn permit(tenant:&str,actor:&str,generation:u64,nbf:u64,exp:u64)->String{
        let payload=format!("attoepoch1.epoch-a.{tenant}.{actor}.{generation}.{nbf}.{exp}");
        let sig:Signature=signing_key().sign(payload.as_bytes());
        let mut hex=String::new();for b in sig.to_bytes(){hex.push_str(&format!("{b:02x}"));}
        format!("{payload}.{hex}")
    }
    #[test]
    fn durable_supervisor_permit_admits_existing_fenced_budget(){
        let t=Temp::new();
        let mut b=FencedTenantBudget::open_supervised(&t.0,"Tenant_42",64,32,2,
            "epoch-a",signing_key().verifying_key().to_bytes()).unwrap();
        let p=permit("Tenant_42","actor-one",1,100,200);
        // Exact output fixture shared with atto-durable-objects.atto M1.
        assert_eq!(p,"attoepoch1.epoch-a.Tenant_42.actor-one.1.100.200.e1153025f7e89040f9043b7c52a76ca93815c47db488ac484946837851e3f3338ac4391d5ea8bfad63ae7dc0aa712c7c617b74ac418fea58fc84bbd56b81640d");
        let actor=b.start_verified("actor-one",&p,1,100).unwrap();
        assert_eq!(actor.generation(),1);
        assert_eq!(b.allocate(&actor,8),Ok(Ref32(1)));
        assert_eq!(b.charged_bytes(),Ok(8));
    }
    #[test]
    fn no_unsupervised_fallback_in_supervisor_mode(){
        let t=Temp::new();let mut b=FencedTenantBudget::open_supervised(&t.0,
            "Tenant_42",64,32,2,"epoch-a",signing_key().verifying_key().to_bytes()).unwrap();
        assert_eq!(b.start("actor-one"),Err(EpochError::SupervisorRequired));
        assert_eq!(b.charged_bytes(),Ok(0));
    }
    #[test]
    fn signed_permit_tenant_actor_generation_signature_and_time_are_checked(){
        let t=Temp::new();let mut b=FencedTenantBudget::open_supervised(&t.0,
            "Tenant_42",64,32,2,"epoch-a",signing_key().verifying_key().to_bytes()).unwrap();
        let valid=permit("Tenant_42","actor-one",1,100,200);
        for bad in [valid.replace("Tenant_42","tenant_42"),valid.replace("actor-one","actor-two"),
            valid.replace("epoch-a","epoch-b"),valid.replace(".1.100.",".2.100."),
            valid.replace(".200.",".201."),format!("{valid}\n")]{
            assert!(b.start_verified("actor-one",&bad,1,150).is_err());
            assert_eq!(b.charged_bytes(),Ok(0));
        }
        assert_eq!(b.start_verified("actor-one",&valid,2,150),Err(EpochError::StaleGeneration));
        assert_eq!(b.start_verified("actor-one",&valid,1,99),Err(EpochError::NotYetValid));
        assert_eq!(b.start_verified("actor-one",&valid,1,200),Err(EpochError::Expired));
    }
    #[test]
    fn signed_admission_still_uses_the_single_existing_budget_and_epoch_fence(){
        let t=Temp::new();let key=signing_key();
        let mut first=FencedTenantBudget::open_supervised(&t.0,"Tenant_42",64,32,2,
            "epoch-a",key.verifying_key().to_bytes()).unwrap();
        let old=permit("Tenant_42","actor-one",1,100,200);
        let actor=first.start_verified("actor-one",&old,1,120).unwrap();
        let mut restarted=FencedTenantBudget::open_supervised(&t.0,"Tenant_42",64,32,2,
            "epoch-a",key.verifying_key().to_bytes()).unwrap();
        assert_eq!(first.allocate(&actor,8),Err(EpochError::StaleEpoch));
        let new=permit("Tenant_42","actor-two",2,100,200);
        assert!(restarted.start_verified("actor-two",&new,2,120).is_ok());
    }
}
