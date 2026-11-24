## MODIFIED Requirements

### Requirement: Template bundle layout
Ordinary legacy-only templates SHALL remain folders under the config directory's templates/ with template.json as an ordinary project document, assets/ and optional poster.jpg. Feature-bearing bundles SHALL retain those locations but template.json SHALL be a strict v3 template snapshot with the versioned templateSnapshot marker and manifest-digest linkage in feature-integration-v1.md. A complete strict manifest SHALL describe required features, closure and slot obligations. Direct project opening SHALL refuse this wrapper instead of bypassing required fills; only validated instantiation SHALL produce a normal committed Project. Retained-feature-only bundles SHALL use this specialization even without module instances.

#### Scenario: Library location
- **WHEN** the template library is read for config directory C
- **THEN** folders SHALL still be discovered under C/templates and classified by their validated template kind

#### Scenario: Snapshot is not an instantiated Project
- **WHEN** a caller tries to open a feature template snapshot directly, even when definition defaults could supply missing required slots
- **THEN** ordinary project opening SHALL refuse rather than treat the template as successfully instantiated

### Requirement: Saving a template
For legacy-only Projects without module or retained timing features, the system SHALL pack an open project into a new bundle named after the requested name, SHALL refuse a name whose bundle already exists, SHALL blank the path of every placeholder media, SHALL copy every other media file and every font into assets/ with a bundle-relative path, SHALL refuse a non-placeholder media item with an empty path, and SHALL write a poster on a best-effort basis. This SHALL be reachable through RPC template.save. Module or retained-feature Projects SHALL be refused by this legacy route before writes with guidance to moduleTemplate.save; the specialized operation SHALL satisfy the module closure, slot and workspace requirements below.

#### Scenario: Duplicate name
- **WHEN** template.save names an existing bundle with template.json
- **THEN** it SHALL refuse with "a template named … already exists" without overwriting

#### Scenario: Placeholder media path is not bundled
- **WHEN** an ordinary placeholder media is saved
- **THEN** its path SHALL be empty and its file SHALL not be copied

#### Scenario: Module source on legacy save
- **WHEN** a module-bearing Project reaches legacy save
- **THEN** it SHALL refuse before copying rather than publish an incomplete closure

### Requirement: Listing templates and slots
For ordinary legacy-only bundles without retained timing features, the system SHALL list every parseable bundle in name order, skipping folders that do not parse, and describe path, name, output width/height, frame rate fraction, poster presence and slots. Ordinary slots SHALL be placeholder media with mediaId, name, kind and seconds summed from their clips on the active or first timeline, ordered by earliest clip start. This SHALL remain exposed as RPC template.list and MCP template_list. Module/retained-feature-bearing and identified invalid-feature bundles SHALL not be presented as ordinary zero-slot-ready entries; moduleTemplate.list SHALL provide the explicit module classification and diagnostics defined below.

#### Scenario: Broken ordinary bundle
- **WHEN** an ordinary bundle has unreadable template.json
- **THEN** it SHALL be omitted and other ordinary templates SHALL remain listed

#### Scenario: Slot duration
- **WHEN** an ordinary placeholder is used for two and three seconds on the selected timeline
- **THEN** its reported seconds SHALL be five

#### Scenario: Missing module manifest
- **WHEN** template.json contains module markers but the module manifest is absent or invalid
- **THEN** module-aware discovery SHALL report invalid-module and legacy listing SHALL not advertise an ordinary fillable template

### Requirement: Instantiating a template
For legacy-only templates without retained timing features, the system SHALL instantiate into a new project folder only when every slot has a fill, SHALL probe every fill before creating anything on the RPC/MCP path, SHALL copy bundle assets and rewrite assets/ paths to project-local absolute paths, SHALL upgrade retired effect links and mask effects, SHALL apply fills as one Command::Batch of Command::FillSlot, SHALL save the document, and SHALL then open the project and return its summary. Ordinary fills SHALL take only {mediaId,file}. Legacy instantiation SHALL detect module/retained-feature markers and template wrappers/manifests before destination creation and refuse with guidance to moduleTemplate.instantiate. The specialized module operation SHALL create without implicit opening under the workspace requirements below.

#### Scenario: Missing fill
- **WHEN** ordinary instantiation supplies two of three slots
- **THEN** it SHALL fail with "1 slot(s) still need a clip"

#### Scenario: Unprobeable fill
- **WHEN** an ordinary fill cannot be probed
- **THEN** it SHALL fail before creating a project folder

#### Scenario: Module input on legacy route
- **WHEN** legacy instantiation encounters a module bundle
- **THEN** it SHALL refuse before creation rather than assume its module slots are filled

## ADDED Requirements

### Requirement: Portable module closure and explicit slot policy
Module-aware bundles SHALL preserve the template.json/assets/optional-poster layout and add a strict manifest with complete transitive/local/clock/default/reset-reachable closure. Every dependency SHALL satisfy target-audience redistribution and packing rights, not merely read permission. Relocation SHALL change locators only; content changes SHALL receive new digests without rewriting published definitions. Internal workspace receipts/ACL metadata SHALL not leak through recursive packaging.

Slots SHALL follow the closed required/default policy and normalized targets in design.md. Required slots SHALL demand explicit fills and have no default; default slots SHALL have a valid explicit default. No captured target fallback SHALL satisfy a missing required fill. Explicit overrides conflicting with a slot target, overlapping normalized mutation addresses, unknown/duplicate fills and incompatible fan-out SHALL fail. Slot targets SHALL be complete root bindings or the declared playbackDuration adapter, not arbitrary private clock fields. Required-slot removal of a captured binding SHALL not remove still-reachable definition/reset/default dependencies.

#### Scenario: Required versus default
- **WHEN** a required slot is omitted despite a definition fallback, or a default slot is omitted
- **THEN** the former SHALL fail missing-fill and the latter SHALL use its declared manifest default

#### Scenario: Fan-out and overlapping writes
- **WHEN** one supplied value violates any fan-out target, or two slots address the same normalized mutation target
- **THEN** no partial fill SHALL be installed

#### Scenario: Private default resource
- **WHEN** a reset-reachable font or dependency lacks redistribution rights for the target audience
- **THEN** save SHALL refuse rather than omit it or widen ACLs

### Requirement: Staged module-aware fill and readiness
All ordinary/module fills SHALL be probed and ingested before destination visibility. A private staged Project SHALL apply ordinary FillSlot unchanged, then explicit module binding/duration operations, and validate the complete final canonical closure and exact-context readiness of every affected instance. Ordinary media replacement SHALL not float module ResourceRef pins. Module-aware listing SHALL report kind, slot policies/pending fills, canonical/runtime readiness or sanitized invalid-manifest status; an empty ordinary slot list SHALL not imply module readiness.

#### Scenario: Ordinary source replacement
- **WHEN** ordinary FillSlot replaces a source media item
- **THEN** existing FillSlot timing semantics SHALL remain unchanged and independent module pins SHALL remain fixed unless explicitly rebound

#### Scenario: Fill parses but cannot render
- **WHEN** a fill probes successfully but violates a module's verified coverage or numeric/context constraints
- **THEN** new Project creation SHALL fail before visibility without rolling back a separate prior publication

### Requirement: Workspace creation authority and atomic visibility
Module save/creation SHALL use the existing draft-workspace authority namespace and canonical-intent lookup-first protocol before any destination Session exists. It SHALL reserve bounded identities/outcomes/destination/staging capacity, prepare privately, and revalidate grants, fingerprints, audience, cancellation/revocation and destination absence at commit. A complete staged folder containing all data and the authoritative commit record SHALL become visible through one supported no-replace atomic rename; ledger/catalog indexes SHALL reconcile from that record, not claim cross-store atomicity. Unsafe paths, symlinks/devices, collisions, hash failures and unsupported atomic primitives SHALL refuse. Retry/tombstone retention, same-epoch minimal outcomes, draining work and undeleted-byte quotas SHALL preserve M0/M1 semantics.

#### Scenario: Lost creation reply
- **WHEN** creation commits but its reply is lost
- **THEN** same-epoch matching retry SHALL return the same minimal object identity without duplicating creation, even if its preparation expired

#### Scenario: Revoke and visibility race
- **WHEN** cancellation/task revoke wins before commit
- **THEN** no successful object SHALL become visible; if commit wins first, cancellation SHALL report alreadyCommitted and later read revocation MAY deny access

#### Scenario: Failed cleanup or destination collision
- **WHEN** private cleanup fails or another object occupies the target
- **THEN** undeleted bytes SHALL remain charged and no existing target SHALL be overwritten

### Requirement: Creation and opening are separate operations
Module-template creation SHALL return a durable Project identity with created=true and opened=false. Opening SHALL be a separate explicit operation using existing ProjectLock/ownership rules. Creation retries SHALL not implicitly open or reopen. Open failure SHALL leave the committed Project intact and SHALL not change its creation outcome. Restart SHALL change epoch without promising cross-crash exactly-once.

#### Scenario: Open fails after creation
- **WHEN** an independently requested open is refused by ownership/window state
- **THEN** the created Project SHALL remain intact, its creation receipt SHALL remain opened=false, and retrying creation SHALL neither recreate nor reopen it
