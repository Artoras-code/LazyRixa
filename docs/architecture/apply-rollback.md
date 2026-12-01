
# LazyRixa Apply & Rollback Engine

## Status

Design proposal for Alpha 2.

No live configuration modification is currently implemented.

## Objective

Provide a safe transaction mechanism for applying Linux
desktop configurations while preserving the ability to
restore the previous state.

Initial target: Hyprland.

## Architecture

The implementation belongs to LazyRixa Core (Rust).

Studio communicates with the Core through IPC.

Studio must never write directly to the active desktop
configuration.

## Transaction lifecycle

1. VALIDATE
2. BACKUP
3. STAGE
4. APPLY
5. AWAIT_CONFIRMATION
6. CONFIRMED or ROLLED_BACK

## Validation

Before any modification:

- Validate the project ID.
- Verify the selected project exists.
- Verify the configuration is a regular UTF-8 file.
- Reject unsupported file types.
- Enforce file-size limits.
- Validate destination ownership and permissions.
- Detect concurrent changes.
- Reject unsafe paths and traversal.
- Reject symlink destinations during initial live-apply support.

## Backup

Before changing a destination:

- Record the original configuration.
- Record whether the destination existed.
- Preserve necessary file metadata.
- Store the backup inside a private transaction directory.
- Synchronize backup data before proceeding.
- Record transaction state durably.

A transaction must not proceed if backup creation fails.

## Staging

Write the proposed configuration to a temporary file.

Temporary files must:

- Be created exclusively.
- Use restrictive permissions.
- Be located on the destination filesystem.
- Be synchronized before installation.

## Apply

Initial implementation:

- Only isolated test directories.
- No writes to the active desktop.
- No Hyprland reload commands.

Future implementation:

- Require explicit user approval.
- Atomically install the staged configuration.
- Record the applied state durably.
- Reload the supported desktop component.
- Start a confirmation timeout.

## Confirmation

Users may confirm that the new configuration works.

When confirmed, the transaction is finalized.

If confirmation is not received within the configured
timeout, LazyRixa must attempt rollback.

## Rollback

Rollback must:

- Restore the previous configuration.
- Restore the previous absence of a file when applicable.
- Use atomic replacement where possible.
- Preserve recoverable backup data.
- Record recovery results.
- Report failures explicitly.

Rollback must be idempotent.

## Crash recovery

Transaction metadata must survive process termination.

On startup, LazyRixa must identify unfinished transactions
and offer safe recovery.

Recovery must not depend on Studio remaining open.

## Symlink policy

Symlinks may be resolved during read-only import.

The initial apply implementation must reject symlink
destinations rather than overwrite or follow them.

Support for dotfile managers requires a separate explicit
policy and additional tests.

## Security

- No arbitrary shell command execution.
- No unrestricted filesystem destinations.
- No symlink traversal inside the private vault.
- No silent overwriting of concurrent edits.
- No application without an available recovery plan.
- No automatic deletion of failed recovery data.

## IPC proposal

Future operations:

- apply.preview
- apply.prepare
- apply.commit
- apply.confirm
- apply.rollback
- apply.status

Mutating operations must validate transaction identifiers
and expected revisions.

## Implementation phases

Phase 1: Isolated transaction model and unit tests.

Phase 2: Backup and rollback inside temporary directories.

Phase 3: Crash recovery and concurrency tests.

Phase 4: IPC integration.

Phase 5: Studio controls and confirmation interface.

Phase 6: Explicitly approved live Hyprland integration.

## Required tests

- Apply a valid isolated configuration.
- Roll back to the previous content.
- Restore a previously absent destination.
- Reject an invalid destination.
- Reject a symlink destination.
- Reject oversized or invalid content.
- Reject stale revisions.
- Reject concurrent transactions.
- Recover an interrupted transaction.
- Preserve backups when recovery fails.
- Verify no active configuration is touched.
