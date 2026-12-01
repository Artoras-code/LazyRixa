use super::apply::{ApplyEvent, ApplyPhase, ApplyPlan};

use std::io;

pub trait PreparationBackend {
    fn verify_destination(&mut self, plan: &ApplyPlan) -> io::Result<()>;
    fn persist(&mut self, plan: &ApplyPlan) -> io::Result<()>;
    fn create_backup(&mut self, plan: &ApplyPlan) -> io::Result<()>;
    fn create_stage(&mut self, plan: &ApplyPlan) -> io::Result<()>;
}

fn advance(plan: &mut ApplyPlan, event: ApplyEvent) -> io::Result<()> {
    plan.record(event)
        .map_err(|error| io::Error::other(format!("Invalid transaction transition: {error:?}")))
}

pub fn prepare<B: PreparationBackend>(
    backend: &mut B,
    mut plan: ApplyPlan,
) -> io::Result<ApplyPlan> {
    if plan.phase != ApplyPhase::Validated {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Transaction is not in validated state",
        ));
    }

    backend.verify_destination(&plan)?;

    backend.persist(&plan)?;

    backend.create_backup(&plan)?;

    advance(&mut plan, ApplyEvent::BackupPersisted)?;

    backend.persist(&plan)?;

    backend.create_stage(&plan)?;

    advance(&mut plan, ApplyEvent::StagePersisted)?;

    backend.persist(&plan)?;

    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        current_revision: String,
        actions: Vec<&'static str>,
        checkpoint: Option<ApplyPhase>,
        fail_on: Option<&'static str>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                current_revision: "revision-1".to_string(),
                actions: Vec::new(),
                checkpoint: None,
                fail_on: None,
            }
        }

        fn failing_at(operation: &'static str) -> Self {
            Self {
                fail_on: Some(operation),
                ..Self::new()
            }
        }

        fn perform(&mut self, operation: &'static str) -> io::Result<()> {
            self.actions.push(operation);

            if self.fail_on == Some(operation) {
                return Err(io::Error::other("Simulated backend failure"));
            }

            Ok(())
        }
    }

    impl PreparationBackend for MockBackend {
        fn verify_destination(&mut self, plan: &ApplyPlan) -> io::Result<()> {
            self.perform("verify")?;

            plan.verify_revision(&self.current_revision).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "Destination revision changed")
            })
        }

        fn persist(&mut self, plan: &ApplyPlan) -> io::Result<()> {
            let operation = match plan.phase {
                ApplyPhase::Validated => "persist:validated",
                ApplyPhase::BackedUp => "persist:backed_up",
                ApplyPhase::Staged => "persist:staged",
                _ => "persist:unexpected",
            };

            self.perform(operation)?;

            self.checkpoint = Some(plan.phase);

            Ok(())
        }

        fn create_backup(&mut self, _plan: &ApplyPlan) -> io::Result<()> {
            self.perform("backup")
        }

        fn create_stage(&mut self, _plan: &ApplyPlan) -> io::Result<()> {
            self.perform("stage")
        }
    }

    fn example_plan() -> ApplyPlan {
        ApplyPlan::new("rice-demo", "hyprland.lua", "revision-1").unwrap()
    }

    #[test]
    fn prepares_transaction_in_correct_order() {
        let mut backend = MockBackend::new();

        let result = prepare(&mut backend, example_plan()).unwrap();

        assert_eq!(result.phase, ApplyPhase::Staged);

        assert_eq!(backend.checkpoint, Some(ApplyPhase::Staged));

        assert_eq!(
            backend.actions,
            [
                "verify",
                "persist:validated",
                "backup",
                "persist:backed_up",
                "stage",
                "persist:staged",
            ]
        );
    }

    #[test]
    fn refuses_preparing_transaction_twice() {
        let mut backend = MockBackend::new();
        let mut plan = example_plan();

        plan.phase = ApplyPhase::Staged;

        assert!(prepare(&mut backend, plan).is_err());

        assert!(backend.actions.is_empty());
    }

    #[test]
    fn refuses_stale_revision_before_backup() {
        let mut backend = MockBackend::new();

        backend.current_revision = "revision-2".to_string();

        assert!(prepare(&mut backend, example_plan()).is_err());

        assert_eq!(backend.actions, ["verify"]);

        assert_eq!(backend.checkpoint, None);
    }

    #[test]
    fn stops_when_backup_fails() {
        let mut backend = MockBackend::failing_at("backup");

        assert!(prepare(&mut backend, example_plan()).is_err());

        assert_eq!(backend.actions, ["verify", "persist:validated", "backup",]);

        assert_eq!(backend.checkpoint, Some(ApplyPhase::Validated));
    }

    #[test]
    fn preserves_backup_checkpoint_when_staging_fails() {
        let mut backend = MockBackend::failing_at("stage");

        assert!(prepare(&mut backend, example_plan()).is_err());

        assert_eq!(backend.checkpoint, Some(ApplyPhase::BackedUp));

        assert_eq!(backend.actions.last(), Some(&"stage"));
    }

    #[test]
    fn never_stages_when_backup_journal_fails() {
        let mut backend = MockBackend::failing_at("persist:backed_up");

        assert!(prepare(&mut backend, example_plan()).is_err());

        assert_eq!(backend.checkpoint, Some(ApplyPhase::Validated));

        assert_eq!(
            backend.actions,
            ["verify", "persist:validated", "backup", "persist:backed_up",]
        );
    }
}
