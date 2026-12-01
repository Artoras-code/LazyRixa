use super::apply::ApplyPlan;

use serde_json::{Value, json};
use std::fs::File;
use std::io::{self, Read};

const TRANSACTION_ID_BYTES: usize = 16;
const IDENTITY_SCHEMA_VERSION: u64 = 1;
const HEX: &[u8; 16] = b"0123456789abcdef";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionIdentity {
    pub transaction_id: String,
    pub project_id: String,
    pub filename: String,
    pub expected_revision: String,
}

fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn validate_transaction_id(value: &str) -> io::Result<()> {
    if value.len() != TRANSACTION_ID_BYTES * 2
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(invalid_data("Invalid transaction identifier"));
    }

    Ok(())
}

impl TransactionIdentity {
    pub fn generate(plan: &ApplyPlan) -> io::Result<Self> {
        let mut random = [0u8; TRANSACTION_ID_BYTES];

        File::open("/dev/urandom")?.read_exact(&mut random)?;

        let mut transaction_id = String::with_capacity(TRANSACTION_ID_BYTES * 2);

        for byte in random {
            transaction_id.push(HEX[(byte >> 4) as usize] as char);

            transaction_id.push(HEX[(byte & 0x0f) as usize] as char);
        }

        Self::from_parts(&transaction_id, plan)
    }

    pub fn from_parts(transaction_id: &str, plan: &ApplyPlan) -> io::Result<Self> {
        validate_transaction_id(transaction_id)?;

        ApplyPlan::new(&plan.project_id, &plan.filename, &plan.expected_revision)
            .map_err(|_| invalid_data("Invalid transaction plan"))?;

        if plan.expected_revision.is_empty() {
            return Err(invalid_data("Missing expected revision"));
        }

        Ok(Self {
            transaction_id: transaction_id.to_string(),
            project_id: plan.project_id.clone(),
            filename: plan.filename.clone(),
            expected_revision: plan.expected_revision.clone(),
        })
    }

    pub fn to_value(&self) -> Value {
        json!({
            "identity_schema_version": IDENTITY_SCHEMA_VERSION,
            "transaction_id": self.transaction_id,
            "project_id": self.project_id,
            "filename": self.filename,
            "expected_revision": self.expected_revision
        })
    }

    pub fn from_value(document: &Value) -> io::Result<Self> {
        if document
            .get("identity_schema_version")
            .and_then(Value::as_u64)
            != Some(IDENTITY_SCHEMA_VERSION)
        {
            return Err(invalid_data("Unsupported identity schema"));
        }

        let transaction_id = document
            .get("transaction_id")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid_data("Missing transaction ID"))?;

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

        let plan = ApplyPlan::new(project_id, filename, expected_revision)
            .map_err(|_| invalid_data("Invalid stored transaction"))?;

        Self::from_parts(transaction_id, &plan)
    }

    pub fn verify_plan(&self, plan: &ApplyPlan) -> io::Result<()> {
        if self.project_id != plan.project_id
            || self.filename != plan.filename
            || self.expected_revision != plan.expected_revision
        {
            return Err(invalid_data("Transaction plan mismatch"));
        }

        Ok(())
    }

    pub fn verify_backup(
        &self,
        backup_transaction_id: &str,
        backup_filename: &str,
    ) -> io::Result<()> {
        validate_transaction_id(backup_transaction_id)?;

        if self.transaction_id != backup_transaction_id || self.filename != backup_filename {
            return Err(invalid_data("Backup identity mismatch"));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_ID: &str = "0123456789abcdef0123456789abcdef";
    const OTHER_ID: &str = "fedcba9876543210fedcba9876543210";

    fn example_plan() -> ApplyPlan {
        ApplyPlan::new("rice-demo", "hyprland.lua", "revision-1").unwrap()
    }

    fn example_identity() -> TransactionIdentity {
        TransactionIdentity::from_parts(TEST_ID, &example_plan()).unwrap()
    }

    #[test]
    fn generates_distinct_transaction_ids() {
        let plan = example_plan();

        let first = TransactionIdentity::generate(&plan).unwrap();
        let second = TransactionIdentity::generate(&plan).unwrap();

        assert_ne!(first.transaction_id, second.transaction_id);

        assert_eq!(first.transaction_id.len(), TRANSACTION_ID_BYTES * 2);

        validate_transaction_id(&first.transaction_id).unwrap();
        validate_transaction_id(&second.transaction_id).unwrap();
    }

    #[test]
    fn serializes_and_reopens_identity() {
        let original = example_identity();

        let document = original.to_value();

        let reopened = TransactionIdentity::from_value(&document).unwrap();

        assert_eq!(reopened, original);
    }

    #[test]
    fn rejects_invalid_transaction_ids() {
        for id in [
            "",
            "12345",
            "0123456789ABCDEF0123456789ABCDEF",
            "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
            "../0123456789abcdef0123456789abc",
        ] {
            assert!(TransactionIdentity::from_parts(id, &example_plan()).is_err());
        }
    }

    #[test]
    fn rejects_invalid_project_identity() {
        let mut plan = example_plan();

        plan.project_id = "../unsafe".to_string();

        assert!(TransactionIdentity::from_parts(TEST_ID, &plan).is_err());
    }

    #[test]
    fn rejects_empty_expected_revision() {
        let mut plan = example_plan();

        plan.expected_revision = String::new();

        assert!(TransactionIdentity::from_parts(TEST_ID, &plan).is_err());
    }

    #[test]
    fn detects_changed_transaction_plan() {
        let identity = example_identity();

        assert!(identity.verify_plan(&example_plan()).is_ok());

        let mut changed = example_plan();

        changed.expected_revision = "revision-2".to_string();

        assert!(identity.verify_plan(&changed).is_err());

        changed = example_plan();
        changed.filename = "hyprland.conf".to_string();

        assert!(identity.verify_plan(&changed).is_err());
    }

    #[test]
    fn rejects_mismatched_backup_identity() {
        let identity = example_identity();

        assert!(identity.verify_backup(TEST_ID, "hyprland.lua").is_ok());

        assert!(identity.verify_backup(OTHER_ID, "hyprland.lua").is_err());

        assert!(identity.verify_backup(TEST_ID, "hyprland.conf").is_err());
    }

    #[test]
    fn rejects_invalid_serialized_identity() {
        let identity = example_identity();

        let mut document = identity.to_value();

        document["identity_schema_version"] = json!(2);

        assert!(TransactionIdentity::from_value(&document).is_err());

        document = identity.to_value();

        document["transaction_id"] = Value::Null;

        assert!(TransactionIdentity::from_value(&document).is_err());

        document = identity.to_value();

        document["project_id"] = json!("../unsafe");

        assert!(TransactionIdentity::from_value(&document).is_err());
    }
}
