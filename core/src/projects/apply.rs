use super::manager::project_slug;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyPhase {
    Validated,
    BackedUp,
    Staged,
    Applied,
    AwaitingConfirmation,
    Confirmed,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyEvent {
    BackupPersisted,
    StagePersisted,
    ConfigurationInstalled,
    ConfirmationRequested,
    UserConfirmed,
    PreviousConfigurationRestored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyError {
    InvalidProject,
    UnsupportedFile,
    StaleRevision,
    InvalidTransition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyPlan {
    pub project_id: String,
    pub filename: String,
    pub expected_revision: String,
    pub phase: ApplyPhase,
}

impl ApplyPlan {
    pub fn new(
        project_id: &str,
        filename: &str,
        expected_revision: &str,
    ) -> Result<Self, ApplyError> {
        let normalized = project_slug(project_id).map_err(|_| ApplyError::InvalidProject)?;

        if normalized != project_id {
            return Err(ApplyError::InvalidProject);
        }

        if !matches!(filename, "hyprland.lua" | "hyprland.conf") {
            return Err(ApplyError::UnsupportedFile);
        }

        Ok(Self {
            project_id: project_id.to_string(),
            filename: filename.to_string(),
            expected_revision: expected_revision.to_string(),
            phase: ApplyPhase::Validated,
        })
    }

    pub fn verify_revision(&self, current_revision: &str) -> Result<(), ApplyError> {
        if self.expected_revision == current_revision {
            Ok(())
        } else {
            Err(ApplyError::StaleRevision)
        }
    }

    pub fn record(&mut self, event: ApplyEvent) -> Result<(), ApplyError> {
        use ApplyEvent::*;
        use ApplyPhase::*;

        let next = match (self.phase, event) {
            (Validated, BackupPersisted) => BackedUp,

            (BackedUp, StagePersisted) => Staged,

            (Staged, ConfigurationInstalled) => Applied,

            (Applied, ConfirmationRequested) => AwaitingConfirmation,

            (AwaitingConfirmation, UserConfirmed) => Confirmed,

            (BackedUp | Staged | Applied | AwaitingConfirmation, PreviousConfigurationRestored) => {
                RolledBack
            }

            (RolledBack, PreviousConfigurationRestored) => RolledBack,

            _ => return Err(ApplyError::InvalidTransition),
        };

        self.phase = next;

        Ok(())
    }

    pub fn is_finished(&self) -> bool {
        self.phase == ApplyPhase::Confirmed || self.phase == ApplyPhase::RolledBack
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_plan() -> ApplyPlan {
        ApplyPlan::new("rice-demo", "hyprland.lua", "revision-1").unwrap()
    }

    #[test]
    fn completes_valid_transaction_lifecycle() {
        let mut plan = example_plan();

        assert_eq!(plan.project_id, "rice-demo");
        assert_eq!(plan.filename, "hyprland.lua");
        assert_eq!(plan.phase, ApplyPhase::Validated);
        assert!(!plan.is_finished());

        plan.record(ApplyEvent::BackupPersisted).unwrap();
        assert_eq!(plan.phase, ApplyPhase::BackedUp);

        plan.record(ApplyEvent::StagePersisted).unwrap();
        assert_eq!(plan.phase, ApplyPhase::Staged);

        plan.record(ApplyEvent::ConfigurationInstalled).unwrap();
        assert_eq!(plan.phase, ApplyPhase::Applied);

        plan.record(ApplyEvent::ConfirmationRequested).unwrap();
        assert_eq!(plan.phase, ApplyPhase::AwaitingConfirmation);

        plan.record(ApplyEvent::UserConfirmed).unwrap();

        assert_eq!(plan.phase, ApplyPhase::Confirmed);
        assert!(plan.is_finished());
    }

    #[test]
    fn rejects_invalid_project_identifiers() {
        assert_eq!(
            ApplyPlan::new("../hypr", "hyprland.lua", "r1"),
            Err(ApplyError::InvalidProject)
        );

        assert_eq!(
            ApplyPlan::new("Rice Demo", "hyprland.lua", "r1"),
            Err(ApplyError::InvalidProject)
        );
    }

    #[test]
    fn rejects_unsupported_configuration_files() {
        assert_eq!(
            ApplyPlan::new("rice-demo", "../../config", "r1"),
            Err(ApplyError::UnsupportedFile)
        );

        assert_eq!(
            ApplyPlan::new("rice-demo", "script.sh", "r1"),
            Err(ApplyError::UnsupportedFile)
        );
    }

    #[test]
    fn rejects_stale_revisions() {
        let plan = example_plan();

        assert!(plan.verify_revision("revision-1").is_ok());

        assert_eq!(
            plan.verify_revision("revision-2"),
            Err(ApplyError::StaleRevision)
        );
    }

    #[test]
    fn refuses_staging_without_backup() {
        let mut plan = example_plan();

        assert_eq!(
            plan.record(ApplyEvent::StagePersisted),
            Err(ApplyError::InvalidTransition)
        );

        assert_eq!(plan.phase, ApplyPhase::Validated);
    }

    #[test]
    fn refuses_confirmation_before_request() {
        let mut plan = example_plan();

        plan.record(ApplyEvent::BackupPersisted).unwrap();
        plan.record(ApplyEvent::StagePersisted).unwrap();

        assert_eq!(
            plan.record(ApplyEvent::UserConfirmed),
            Err(ApplyError::InvalidTransition)
        );

        assert_eq!(plan.phase, ApplyPhase::Staged);
    }

    #[test]
    fn rollback_requires_backup_and_is_idempotent() {
        let mut plan = example_plan();

        assert_eq!(
            plan.record(ApplyEvent::PreviousConfigurationRestored),
            Err(ApplyError::InvalidTransition)
        );

        plan.record(ApplyEvent::BackupPersisted).unwrap();

        plan.record(ApplyEvent::PreviousConfigurationRestored)
            .unwrap();

        assert_eq!(plan.phase, ApplyPhase::RolledBack);
        assert!(plan.is_finished());

        plan.record(ApplyEvent::PreviousConfigurationRestored)
            .unwrap();

        assert_eq!(plan.phase, ApplyPhase::RolledBack);
    }

    #[test]
    fn refuses_rollback_after_confirmation() {
        let mut plan = example_plan();

        plan.record(ApplyEvent::BackupPersisted).unwrap();
        plan.record(ApplyEvent::StagePersisted).unwrap();

        plan.record(ApplyEvent::ConfigurationInstalled).unwrap();

        plan.record(ApplyEvent::ConfirmationRequested).unwrap();

        plan.record(ApplyEvent::UserConfirmed).unwrap();

        assert_eq!(
            plan.record(ApplyEvent::PreviousConfigurationRestored),
            Err(ApplyError::InvalidTransition)
        );

        assert_eq!(plan.phase, ApplyPhase::Confirmed);
    }

    #[test]
    fn refuses_reapplying_rolled_back_transaction() {
        let mut plan = example_plan();

        plan.record(ApplyEvent::BackupPersisted).unwrap();

        plan.record(ApplyEvent::PreviousConfigurationRestored)
            .unwrap();

        assert_eq!(
            plan.record(ApplyEvent::ConfigurationInstalled),
            Err(ApplyError::InvalidTransition)
        );

        assert_eq!(plan.phase, ApplyPhase::RolledBack);
    }
}
