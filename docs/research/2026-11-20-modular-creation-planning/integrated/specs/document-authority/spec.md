# document-authority — Candidate Specification

Unregistered draft; no capability ownership or implementation authorization.

## Purpose
Provide one scoped, revisioned authority for GUI and agent document changes without weakening existing project ownership.

## ADDED Requirements

### Requirement: Attached authoritative session identity
The system SHALL bind a document handle to an authorized caller and a live session epoch. GUI-owned edits SHALL reach the GUI's actual Session without opening a second API Session or releasing ProjectLock. Persistent document changes SHALL advance public documentRevision; transient selection and playhead changes SHALL NOT.

#### Scenario: GUI document attachment
- **WHEN** an authorized caller attaches to the project already held by the window
- **THEN** reads and submissions SHALL refer to that Session while legacy project.open retains its refusal behavior

#### Scenario: Session replacement
- **WHEN** the window closes and reopens the same folder
- **THEN** the new epoch SHALL reject old handles, grants and submissions

### Requirement: Atomic scoped staged commit
The authority SHALL atomically validate epoch, caller-bound grant, cancellation, baseRevision and the entire staged effect before committing one batch and recording its revisioned receipt. Worker-supplied actor labels or claims of prior validation SHALL NOT grant authority. Preparation SHALL NOT hold the UI thread while performing expensive I/O or compilation.

#### Scenario: Competing submissions
- **WHEN** A and B submit distinct operations based on revision 7 and A commits first
- **THEN** A SHALL produce revision 8 and B SHALL receive revisionConflict without altering revision 8

##### Example: Stale opacity edit
- **GIVEN** A and B both read revision 7 and propose different opacity values for clip C
- **WHEN** A commits opacity 0.5 and B submits its revision-7 proposal
- **THEN** C SHALL remain 0.5 and B SHALL receive revisionConflict

#### Scenario: Indirect write escapes scope
- **WHEN** a permitted edit would ripple or remove an unauthorized object
- **THEN** scopeViolation SHALL reject the whole staged result without partial mutation

#### Scenario: Forged worker identity
- **WHEN** a caller labels a request with another worker's actorId or grant belonging to another caller
- **THEN** authorization SHALL fail without applying commands

### Requirement: Same-epoch idempotent operation receipts
Each mutation SHALL have an operationId and canonical payload digest separate from taskId. The ledger key SHALL be (authorityKind, stable authorityId, epoch, authenticatedPrincipalId, operationId); document Session and draft workspace stores SHALL have distinct authority identities/epochs. The digest SHALL bind operation kind, semantic target/task, base revision or draft digest and canonical intent/dependencies, not rotating credentials or transient prepared handles. Reauthentication verified as the same principal within the same epoch SHALL preserve receipt identity; a matching display name SHALL not. Within the supported live epoch, an authenticated caller with outcome-read permission SHALL receive the original minimal receipt for the same operationId and digest without another history entry; another digest SHALL be rejected. Receipt capacity exhaustion SHALL reject new operations rather than evict identities that remain retryable. Restart SHALL invalidate the epoch; the system SHALL NOT claim cross-crash exactly-once execution.

#### Scenario: Lost reply
- **WHEN** a committed operation is queried or retried with the same identity and digest
- **THEN** the original outcome SHALL be returned without a second mutation

#### Scenario: Two principals reuse a short operation ID
- **WHEN** principals A and B independently submit operationId 1 to the same live document
- **THEN** their ledger identities SHALL be distinct and neither SHALL receive the other's receipt

#### Scenario: Draft and document stores reuse an ID
- **WHEN** the same principal uses operationId 1 for a draft transform and a document submission
- **THEN** the store-qualified identities SHALL be distinct and neither operation SHALL deduplicate the other

#### Scenario: Reauthentication retry
- **WHEN** a caller rotates credentials and the server verifies the same principal and live epoch
- **THEN** an authorized retry SHALL resolve the same operation receipt, while a newly assigned principal SHALL not inherit it by actor label

#### Scenario: One task performs two operations
- **WHEN** task T submits operation A and then distinct operation B
- **THEN** T SHALL NOT cause B to be misidentified as a retry of A

#### Scenario: Reused operation identity
- **WHEN** the same operationId is submitted with different commands
- **THEN** operationCollision SHALL preserve the first outcome and the document

### Requirement: Dispatch-wide delegated access and outcome visibility
Delegated principals SHALL be denied by default across RPC dispatch, event subscriptions and artifact access, including legacy read/edit/export and ownership entry points. Only explicitly granted operations/resources SHALL be accessible. Trusted-owner privileges SHALL require separate authentication. Shared authority/delegation SHALL be unavailable on anonymous automation mode. Task mutation revocation or expiry SHALL NOT erase the original authenticated principal's and authorized lead's minimal own-operation outcome-read permission within the live epoch; it SHALL revoke broader data/preview/mutation access as specified by the grant.

#### Scenario: Legacy bypass attempt
- **WHEN** a scoped worker attempts legacy project.open, edit.apply, export or another document's read through its delegated connection
- **THEN** dispatch SHALL refuse before accessing data or applying changes

#### Scenario: Lost reply followed by task expiry
- **WHEN** an operation commits, its reply is lost and the task mutation grant expires
- **THEN** the still-authenticated original caller or authorized lead SHALL be able to retrieve the minimal receipt, but not a former full snapshot without current read permission

#### Scenario: Guessing another receipt or artifact
- **WHEN** a worker supplies another task's operation or preview-artifact identifier without read permission
- **THEN** no receipt payload, preview content or event data SHALL be disclosed

### Requirement: Ordered cancellation and bounded undo
Operation cancellation and that operation's commit SHALL be ordered by the same authority; a committed operation SHALL report alreadyCommitted. Task revocation SHALL always prohibit every subsequent uncommitted operation or publication for that task, even when earlier operations have committed, and SHALL return the caller-readable committed receipt summaries without undoing them. Conditional receipt undo SHALL be limited in v1 to the current top batch with no intervening document revision. Timeouts SHALL NOT be represented as proof that no commit occurred.

#### Scenario: Commit precedes cancellation
- **WHEN** the operation commits before cancellation is accepted
- **THEN** cancellation SHALL report alreadyCommitted and SHALL NOT silently undo it

#### Scenario: Task has both committed and pending operations
- **WHEN** task T has committed operation A and is preparing operation B when T is revoked
- **THEN** A SHALL remain committed while B and every later operation for T SHALL be refused

#### Scenario: User edit protects history
- **WHEN** an agent receipt created revision 8 and a user edit created revision 9
- **THEN** receipt undo of revision 8 SHALL return undoConflict and preserve revision 9

#### Scenario: Window closes before reply
- **WHEN** an attached session closes while a request is outstanding
- **THEN** the caller SHALL receive a defined terminal outcome or sessionChanged instead of remaining pending forever
