//! Linux std-only, one-file-per-record WAL. Host reference: NOT signed,
//! multi-writer safe, or rollback-resistant. Requires a trusted exclusive
//! directory and an independently authenticated durable tail sequence.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use super::journal::{Event, JournalRecord, JournaledReconciler, MAX_JOURNAL_RECORDS};
use super::{Desired, Intent};

const MAGIC: &str = "atto.reconciler.wal.v1";
const MAX_BYTES: usize = 2048;
fn bad(s: &'static str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, s) }
fn name(n: u64) -> String { format!("{n:020}.record") }

fn encode(record: &JournalRecord) -> Vec<u8> {
    let mut v = vec![MAGIC.to_owned(), record.sequence.to_string()];
    match &record.event {
        Event::Submit { authenticated_tenant, intent } => {
            v.extend(["submit".into(), authenticated_tenant.clone(),
                intent.tenant_id.clone(), intent.deployment_id.clone(),
                intent.request_id.clone(), intent.expected_revision.to_string()]);
            match &intent.desired {
                Desired::Run { artifact } => v.extend(["run".into(), artifact.clone()]),
                Desired::Stop => v.extend(["stop".into(), "-".into()]),
            }
        }
        event => {
            let (kind, tenant, id, revision) = match event {
                Event::Dispatched { tenant, deployment_id, revision } =>
                    ("dispatched", tenant, deployment_id, revision),
                Event::Ready { tenant, deployment_id, revision } =>
                    ("ready", tenant, deployment_id, revision),
                Event::Failed { tenant, deployment_id, revision } =>
                    ("failed", tenant, deployment_id, revision),
                Event::Restored { tenant, deployment_id, revision } =>
                    ("restored", tenant, deployment_id, revision),
                Event::Stopped { tenant, deployment_id, revision } =>
                    ("stopped", tenant, deployment_id, revision),
                Event::Submit { .. } => unreachable!(),
            };
            v.extend([kind.into(), tenant.clone(), id.clone(), revision.to_string()]);
        }
    }
    (v.join("\n") + "\n").into_bytes()
}
fn number(s: &str) -> io::Result<u64> {
    let n = s.parse::<u64>().map_err(|_| bad("malformed WAL integer"))?;
    if n.to_string() != s { return Err(bad("noncanonical WAL integer")); }
    Ok(n)
}
fn decode(bytes: &[u8]) -> io::Result<JournalRecord> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES || !bytes.ends_with(b"\n") ||
       bytes.contains(&b'\r') || bytes.contains(&0) { return Err(bad("malformed WAL framing")); }
    let text = std::str::from_utf8(bytes).map_err(|_| bad("invalid UTF8"))?;
    let p: Vec<_> = text.split_terminator('\n').collect();
    if p.len() < 6 || p[0] != MAGIC { return Err(bad("WAL schema mismatch")); }
    let sequence = number(p[1])?;
    let event = match p[2] {
        "submit" if p.len() == 10 => {
            let desired = match p[8] {
                "run" => Desired::Run { artifact: p[9].to_owned() },
                "stop" if p[9] == "-" => Desired::Stop,
                _ => return Err(bad("invalid desired state")),
            };
            Event::Submit { authenticated_tenant: p[3].into(),
                intent: Intent { tenant_id: p[4].into(), deployment_id: p[5].into(),
                    request_id: p[6].into(), expected_revision: number(p[7])?, desired } }
        }
        kind if p.len() == 6 => {
            let tenant = p[3].into();
            let deployment_id = p[4].into();
            let revision = number(p[5])?;
            match kind {
                "dispatched" => Event::Dispatched { tenant, deployment_id, revision },
                "ready" => Event::Ready { tenant, deployment_id, revision },
                "failed" => Event::Failed { tenant, deployment_id, revision },
                "restored" => Event::Restored { tenant, deployment_id, revision },
                "stopped" => Event::Stopped { tenant, deployment_id, revision },
                _ => return Err(bad("unknown WAL event")),
            }
        }
        _ => return Err(bad("malformed WAL record")),
    };
    let record = JournalRecord { sequence, event };
    if encode(&record) != bytes { return Err(bad("noncanonical WAL encoding")); }
    Ok(record)
}

pub struct FileWal {
    dir: PathBuf,
    tail: u64,
    poisoned: bool,
}
impl FileWal {
    /// expected_tail MUST come from an independently trusted monotonic anchor.
    /// A directory's record count must never be treated as a trusted tail.
    pub fn open(dir: &Path, expected_tail: u64) -> io::Result<(Self, JournaledReconciler)> {
        if expected_tail > MAX_JOURNAL_RECORDS { return Err(bad("WAL quota")); }
        let info = fs::symlink_metadata(dir)?;
        if !info.is_dir() || info.file_type().is_symlink() {
            return Err(bad("untrusted WAL directory"));
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(dir)? {
            let e = entry?;
            if !e.file_type()?.is_file() || e.file_type()?.is_symlink() {
                return Err(bad("unexpected WAL entry"));
            }
            names.push(e.file_name().into_string().map_err(|_| bad("WAL filename UTF8"))?);
        }
        if names.len() != expected_tail as usize { return Err(bad("WAL tail mismatch")); }
        names.sort_unstable();
        let mut records = Vec::with_capacity(expected_tail as usize);
        for seq in 1..=expected_tail {
            let filename = name(seq);
            if names[(seq - 1) as usize] != filename { return Err(bad("WAL gap")); }
            let path = dir.join(filename);
            let metadata = fs::symlink_metadata(&path)?;
            if !metadata.is_file() || metadata.file_type().is_symlink() ||
               metadata.len() > MAX_BYTES as u64 { return Err(bad("invalid WAL file")); }
            let record = decode(&fs::read(path)?)?;
            if record.sequence != seq { return Err(bad("WAL sequence mismatch")); }
            records.push(record);
        }
        let model = JournaledReconciler::replay(records)
            .map_err(|_| bad("invalid WAL state replay"))?;
        Ok((Self { dir: dir.to_owned(), tail: expected_tail, poisoned: false }, model))
    }

    pub fn tail(&self) -> u64 { self.tail }

    /// Serialized trusted writer only; writes a new immutable sequence file.
    /// On error after attempted file creation the writer is poisoned. Partial
    /// or unexpected files cause future recovery to fail closed.
    /// Directory fsync is Linux/Unix-only; no Windows durability claim.
    pub fn append(&mut self, record: &JournalRecord) -> io::Result<()> {
        if self.poisoned { return Err(bad("WAL poisoned")); }
        if self.tail.checked_add(1) != Some(record.sequence) ||
           record.sequence > MAX_JOURNAL_RECORDS { return Err(bad("WAL append sequence")); }
        if fs::symlink_metadata(&self.dir)?.file_type().is_symlink() {
            return Err(bad("WAL directory symlink"));
        }
        let bytes = encode(record);
        if bytes.len() > MAX_BYTES { return Err(bad("WAL record length")); }
        self.poisoned = true;
        let mut file = OpenOptions::new().write(true).create_new(true)
            .open(self.dir.join(name(record.sequence)))?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        #[cfg(unix)]
        File::open(&self.dir)?.sync_all()?;
        self.tail = record.sequence;
        self.poisoned = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Phase;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let i = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("atto-wal-{}-{i}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Temp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    fn submit(id: &str) -> Event {
        Event::Submit { authenticated_tenant: "tenant1".into(),
            intent: Intent { tenant_id: "tenant1".into(), deployment_id: "app".into(),
                request_id: id.into(), expected_revision: 0,
                desired: Desired::Run { artifact: format!("sha256:{}", "a".repeat(64)) } } }
    }
    #[test] fn fsynced_records_survive_process_restart() {
        let tmp = Temp::new();
        let (mut wal, mut state) = FileWal::open(&tmp.0, 0).unwrap();
        state.execute(submit("request1"), |r| wal.append(r)).unwrap();
        state.execute(Event::Dispatched { tenant: "tenant1".into(),
            deployment_id: "app".into(), revision: 1 }, |r| wal.append(r)).unwrap();
        state.execute(Event::Ready { tenant: "tenant1".into(),
            deployment_id: "app".into(), revision: 1 }, |r| wal.append(r)).unwrap();
        assert_eq!(wal.tail(), 3);
        drop(state); drop(wal);
        let (_, recovered) = FileWal::open(&tmp.0, 3).unwrap();
        assert_eq!(recovered.sequence(), 3);
        assert_eq!(recovered.deployment("tenant1", "app").unwrap().phase, Phase::Healthy);
        assert!(FileWal::open(&tmp.0, 2).is_err());
        assert!(FileWal::open(&tmp.0, 4).is_err());
    }
    #[test] fn tamper_and_truncated_tail_fail_closed() {
        let tmp = Temp::new();
        let (mut wal, mut state) = FileWal::open(&tmp.0, 0).unwrap();
        state.execute(submit("request1"), |r| wal.append(r)).unwrap();
        let file = tmp.0.join(name(1));
        let mut bytes = fs::read(&file).unwrap();
        bytes[0] = b'X';
        fs::write(&file, bytes).unwrap();
        assert!(FileWal::open(&tmp.0, 1).is_err());
        fs::remove_file(file).unwrap();
        assert!(FileWal::open(&tmp.0, 1).is_err());
    }
    #[test] fn unknown_file_and_symlink_fail_closed() {
        let tmp = Temp::new();
        File::create(tmp.0.join("unknown")).unwrap();
        assert!(FileWal::open(&tmp.0, 0).is_err());
        fs::remove_file(tmp.0.join("unknown")).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&tmp.0, tmp.0.join("alias")).unwrap();
            assert!(FileWal::open(&tmp.0, 0).is_err());
        }
    }
    #[test] fn invalid_transition_does_not_append() {
        let tmp = Temp::new();
        let (mut wal, mut state) = FileWal::open(&tmp.0, 0).unwrap();
        let ready = Event::Ready { tenant: "tenant1".into(),
            deployment_id: "app".into(), revision: 1 };
        assert!(state.execute(ready, |r| wal.append(r)).is_err());
        assert_eq!(wal.tail(), 0);
        assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 0);
    }
    #[test] fn concurrent_stale_writer_cannot_overwrite_committed_record() {
        let tmp = Temp::new();
        let (mut first, mut state) = FileWal::open(&tmp.0, 0).unwrap();
        let (mut stale, _) = FileWal::open(&tmp.0, 0).unwrap();
        state.execute(submit("request1"), |r| first.append(r)).unwrap();
        let forged = JournalRecord { sequence: 1, event: submit("requestX") };
        assert!(stale.append(&forged).is_err());
        assert!(stale.append(&forged).is_err());
        assert_eq!(FileWal::open(&tmp.0, 1).unwrap().1.sequence(), 1);
    }
    #[test] fn invalid_encoding_and_noncanonical_numbers_reject() {
        let r = JournalRecord { sequence: 1, event: submit("request1") };
        assert_eq!(decode(&encode(&r)).unwrap(), r);
        let altered = String::from_utf8(encode(&r)).unwrap()
            .replace("atto.reconciler.wal.v1\n1\n", "atto.reconciler.wal.v1\n01\n");
        assert!(decode(altered.as_bytes()).is_err());
        assert!(decode(b"atto.reconciler.wal.v1\n1\nunsupported\nA\nB\n0\n").is_err());
    }
    #[test] fn restarted_reconciler_rejects_stale_worker_and_duplicate_retry() {
        let tmp = Temp::new();
        let (mut wal, mut live) = FileWal::open(&tmp.0, 0).unwrap();
        live.execute(submit("request1"), |r| wal.append(r)).unwrap();
        drop(live); drop(wal);
        let (mut wal, mut recovered) = FileWal::open(&tmp.0, 1).unwrap();
        assert!(recovered.execute(submit("request1"), |_r| {
            panic!("idempotent replay must never write another WAL event");
            #[allow(unreachable_code)] Ok::<_, std::io::Error>(())
        }).is_ok());
        assert_eq!(wal.tail(), 1);
        let stale = Event::Ready { tenant: "tenant1".into(),
            deployment_id: "app".into(), revision: 0 };
        assert!(recovered.execute(stale, |r| wal.append(r)).is_err());
        assert_eq!(wal.tail(), 1);
        let new = Event::Submit { authenticated_tenant: "tenant1".into(),
            intent: Intent { tenant_id: "tenant1".into(), deployment_id: "app".into(),
                request_id: "request2".into(), expected_revision: 1,
                desired: Desired::Run { artifact: format!("sha256:{}", "b".repeat(64)) } } };
        recovered.execute(new, |r| wal.append(r)).unwrap();
        assert_eq!(wal.tail(), 2);
        assert_eq!(FileWal::open(&tmp.0, 2).unwrap().1.sequence(), 2);
    }
    #[test] fn disk_restart_resumes_rollback_and_persists_stop() {
        use crate::{Action, Phase};
        let tmp = Temp::new();
        let (mut wal, mut live) = FileWal::open(&tmp.0, 0).unwrap();
        let tenant = "tenant1".to_owned();
        let deployment_id = "app".to_owned();
        live.execute(submit("request1"), |r| wal.append(r)).unwrap();
        live.execute(Event::Dispatched { tenant: tenant.clone(),
            deployment_id: deployment_id.clone(), revision: 1 },
            |r| wal.append(r)).unwrap();
        live.execute(Event::Ready { tenant: tenant.clone(),
            deployment_id: deployment_id.clone(), revision: 1 },
            |r| wal.append(r)).unwrap();
        live.execute(Event::Submit { authenticated_tenant: tenant.clone(),
            intent: Intent { tenant_id: tenant.clone(), deployment_id: deployment_id.clone(),
                request_id: "request2".into(), expected_revision: 1,
                desired: Desired::Run { artifact: format!("sha256:{}", "b".repeat(64)) } } },
            |r| wal.append(r)).unwrap();
        live.execute(Event::Dispatched { tenant: tenant.clone(),
            deployment_id: deployment_id.clone(), revision: 2 },
            |r| wal.append(r)).unwrap();
        live.execute(Event::Failed { tenant: tenant.clone(),
            deployment_id: deployment_id.clone(), revision: 2 },
            |r| wal.append(r)).unwrap();
        drop(live); drop(wal);
        let (mut wal, mut recovered) = FileWal::open(&tmp.0, 6).unwrap();
        assert!(matches!(recovered.state().plan("tenant1", "app"),
            Action::Restore { revision: 2, .. }));
        recovered.execute(Event::Restored { tenant: tenant.clone(),
            deployment_id: deployment_id.clone(), revision: 2 },
            |r| wal.append(r)).unwrap();
        recovered.execute(Event::Submit { authenticated_tenant: tenant.clone(),
            intent: Intent { tenant_id: tenant.clone(), deployment_id: deployment_id.clone(),
                request_id: "request3".into(), expected_revision: 2,
                desired: Desired::Stop } }, |r| wal.append(r)).unwrap();
        recovered.execute(Event::Stopped { tenant, deployment_id, revision: 3 },
            |r| wal.append(r)).unwrap();
        drop(recovered); drop(wal);
        let (_, stopped) = FileWal::open(&tmp.0, 9).unwrap();
        assert_eq!(stopped.deployment("tenant1", "app").unwrap().phase, Phase::Stopped);
        assert!(stopped.deployment("tenant1", "app").unwrap().artifact.is_none());
    }

}
