use super::apply::{ApplyPhase, ApplyPlan};
use super::vault_guard;

use serde_json::{Value, json};
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};

const JOURNAL_FILE: &str = "transaction.json";
const MAX_JOURNAL_BYTES: usize = 16 * 1024;

static NEXT_JOURNAL: AtomicUsize = AtomicUsize::new(1);

fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn phase_name(phase: ApplyPhase) -> &'static str {
    match phase {
        ApplyPhase::Validated => "validated",
        ApplyPhase::BackedUp => "backed_up",
        ApplyPhase::Staged => "staged",
        ApplyPhase::Applied => "applied",
        ApplyPhase::AwaitingConfirmation => "awaiting_confirmation",
        ApplyPhase::Confirmed => "confirmed",
        ApplyPhase::RolledBack => "rolled_back",
    }
}

fn parse_phase(value: &str) -> io::Result<ApplyPhase> {
    match value {
        "validated" => Ok(ApplyPhase::Validated),
        "backed_up" => Ok(ApplyPhase::BackedUp),
        "staged" => Ok(ApplyPhase::Staged),
        "applied" => Ok(ApplyPhase::Applied),
        "awaiting_confirmation" => Ok(ApplyPhase::AwaitingConfirmation),
        "confirmed" => Ok(ApplyPhase::Confirmed),
        "rolled_back" => Ok(ApplyPhase::RolledBack),
        _ => Err(invalid_data("Unknown transaction phase")),
    }
}

fn validate_private_file(file: &File) -> io::Result<()> {
    let metadata = file.metadata()?;

    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.nlink() != 1
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err(invalid_data("Unsafe transaction journal"));
    }

    Ok(())
}

fn validate_destination(directory: &File) -> io::Result<()> {
    match vault_guard::open_document(directory, OsStr::new(JOURNAL_FILE)) {
        Ok(file) => validate_private_file(&file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn save_journal(directory: &File, plan: &ApplyPlan) -> io::Result<()> {
    ApplyPlan::new(&plan.project_id, &plan.filename, &plan.expected_revision)
        .map_err(|_| invalid_data("Invalid transaction identity"))?;

    let _lease = vault_guard::reserve_vault(directory)?;

    validate_destination(directory)?;

    let document = json!({
        "schema_version": 1,
        "project_id": plan.project_id,
        "filename": plan.filename,
        "expected_revision": plan.expected_revision,
        "phase": phase_name(plan.phase)
    });

    let mut contents = serde_json::to_vec_pretty(&document).map_err(io::Error::other)?;

    contents.push(b'\n');

    if contents.len() > MAX_JOURNAL_BYTES {
        return Err(invalid_data("Transaction journal too large"));
    }

    let ordinal = NEXT_JOURNAL.fetch_add(1, Ordering::Relaxed);

    let temporary = format!(".lazyrixa-journal-{}-{ordinal}.tmp", process::id());

    let mut file = vault_guard::carve_document(directory, OsStr::new(&temporary))?;

    let written = file.write_all(&contents).and_then(|_| file.sync_all());

    drop(file);

    if let Err(error) = written {
        let _ = vault_guard::remove_document(directory, OsStr::new(&temporary));

        return Err(error);
    }

    if let Err(error) = validate_destination(directory) {
        let _ = vault_guard::remove_document(directory, OsStr::new(&temporary));

        return Err(error);
    }

    if let Err(error) =
        vault_guard::rename_document(directory, OsStr::new(&temporary), OsStr::new(JOURNAL_FILE))
    {
        let _ = vault_guard::remove_document(directory, OsStr::new(&temporary));

        return Err(error);
    }

    Ok(())
}

fn load_journal(directory: &File) -> io::Result<ApplyPlan> {
    let file = vault_guard::open_document(directory, OsStr::new(JOURNAL_FILE))?;

    validate_private_file(&file)?;

    if file.metadata()?.len() > MAX_JOURNAL_BYTES as u64 {
        return Err(invalid_data("Transaction journal too large"));
    }

    let mut contents = Vec::new();

    file.take((MAX_JOURNAL_BYTES + 1) as u64)
        .read_to_end(&mut contents)?;

    if contents.len() > MAX_JOURNAL_BYTES {
        return Err(invalid_data("Transaction journal too large"));
    }

    let document: Value = serde_json::from_slice(&contents)
        .map_err(|_| invalid_data("Invalid transaction journal JSON"))?;

    if document.get("schema_version").and_then(Value::as_u64) != Some(1) {
        return Err(invalid_data("Unsupported journal schema"));
    }

    let project_id = document
        .get("project_id")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_data("Missing project ID"))?;

    let filename = document
        .get("filename")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_data("Missing filename"))?;

    let expected_revision = document
        .get("expected_revision")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_data("Missing expected revision"))?;

    let phase = document
        .get("phase")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_data("Missing transaction phase"))?;

    let mut plan = ApplyPlan::new(project_id, filename, expected_revision)
        .map_err(|_| invalid_data("Invalid transaction identity"))?;

    plan.phase = parse_phase(phase)?;

    Ok(plan)
}

fn requires_recovery(plan: &ApplyPlan) -> bool {
    matches!(
        plan.phase,
        ApplyPhase::BackedUp
            | ApplyPhase::Staged
            | ApplyPhase::Applied
            | ApplyPhase::AwaitingConfirmation
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs::{self, Permissions};
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Fixture {
        root: PathBuf,
        journal: File,
    }

    impl Fixture {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();

            let ordinal = NEXT_JOURNAL.fetch_add(1, Ordering::Relaxed);

            let root = std::env::temp_dir().join(format!(
                "lazyrixa-journal-{}-{nonce}-{ordinal}",
                process::id()
            ));

            fs::create_dir(&root).unwrap();

            let path = root.join("journal");

            fs::create_dir(&path).unwrap();

            fs::set_permissions(&path, Permissions::from_mode(0o700)).unwrap();

            let journal = vault_guard::traverse_absolute(&path, false).unwrap();

            Self { root, journal }
        }

        fn journal_path(&self) -> PathBuf {
            self.root.join("journal").join(JOURNAL_FILE)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn example_plan() -> ApplyPlan {
        ApplyPlan::new("rice-demo", "hyprland.lua", "revision-1").unwrap()
    }

    #[test]
    fn persists_and_reopens_transaction() {
        let fixture = Fixture::new();
        let plan = example_plan();

        save_journal(&fixture.journal, &plan).unwrap();

        let restored = load_journal(&fixture.journal).unwrap();

        assert_eq!(restored, plan);

        let mode = fs::metadata(fixture.journal_path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;

        assert_eq!(mode, 0o600);
    }

    #[test]
    fn detects_interrupted_transaction() {
        let fixture = Fixture::new();
        let mut plan = example_plan();

        save_journal(&fixture.journal, &plan).unwrap();

        assert!(!requires_recovery(&plan));

        plan.record(super::super::apply::ApplyEvent::BackupPersisted)
            .unwrap();

        save_journal(&fixture.journal, &plan).unwrap();

        let reopened = load_journal(&fixture.journal).unwrap();

        assert_eq!(reopened.phase, ApplyPhase::BackedUp);
        assert!(requires_recovery(&reopened));
    }

    #[test]
    fn rejects_symlinked_journal() {
        let fixture = Fixture::new();

        let external = fixture.root.join("protected.txt");

        fs::write(&external, "protected\n").unwrap();

        symlink(&external, fixture.journal_path()).unwrap();

        assert!(load_journal(&fixture.journal).is_err());

        assert!(save_journal(&fixture.journal, &example_plan()).is_err());

        assert_eq!(fs::read_to_string(&external).unwrap(), "protected\n");
    }

    #[test]
    fn rejects_corrupt_and_oversized_journal() {
        let fixture = Fixture::new();
        let path = fixture.journal_path();

        fs::write(&path, "invalid json").unwrap();

        fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();

        assert!(load_journal(&fixture.journal).is_err());

        fs::write(&path, vec![b'x'; MAX_JOURNAL_BYTES + 1]).unwrap();

        assert!(load_journal(&fixture.journal).is_err());
    }

    #[test]
    fn rejects_insecure_journal_permissions() {
        let fixture = Fixture::new();

        save_journal(&fixture.journal, &example_plan()).unwrap();

        let path = fixture.journal_path();

        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();

        assert!(load_journal(&fixture.journal).is_err());

        assert!(save_journal(&fixture.journal, &example_plan()).is_err());
    }
}
