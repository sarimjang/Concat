## ADDED Requirements

### Requirement: Analysis cache writer lease

The system SHALL coordinate every cutout mask store and stabilization store by its canonical cache directory. Before choosing/clearing a model, computing missing work, or publishing cache output, a writer SHALL hold both a process-global lease for that directory and an exclusive OS lock on `<cache-dir>/.analysis.lock`. A waiter SHALL be cancellable and, after acquiring the lease, SHALL reopen the store and recompute missing work so completed output is not repeated. Different cache directories SHALL remain able to analyse concurrently. The lock file SHALL remain after release; correctness SHALL depend on the OS lock, not deletion or pid liveness.

#### Scenario: Two registries request one mask store

- **WHEN** two `Cutouts` registries concurrently request the same media-and-subject store
- **THEN** one analyses while the other waits, and the waiter recomputes missing instants after acquiring the lease

#### Scenario: Two processes request one motion store

- **WHEN** two processes concurrently measure the same stabilization store
- **THEN** their OS leases serialize publication and the final store contains every completed covered range without lost updates

#### Scenario: Waiting is cancelled

- **WHEN** a writer waits for an analysis lease and its cancellation flag is raised
- **THEN** it stops waiting without publishing or deleting the holder's files

---
### Requirement: Analysis cache publication is atomic

A mask or motion result SHALL become visible only after its complete bytes have been written to a writer-unique temporary file in the same directory and atomically renamed to the formal path. Temporary names SHALL distinguish concurrent writers by pid and a process-unique counter. On write or rename failure, the writer SHALL remove only its own temporary file and SHALL NOT update the in-memory completion index. Readers SHALL ignore temporary files. A later writer SHALL be able to complete work after an earlier writer crashes and leaves temporary files.

#### Scenario: Reader during mask write

- **WHEN** a mask writer has written only part of its unique temporary PNG
- **THEN** a reader sees no formal mask for that instant and never attempts to decode the partial file

#### Scenario: Writer crashes before motion publish

- **WHEN** a motion writer terminates after writing its unique partial but before rename
- **THEN** the formal motion file remains the previous complete version and the next writer can merge and publish the missing range

## MODIFIED Requirements

### Requirement: Mask cache layout

The system SHALL store masks under `<project>/cache/masks/<media-key>-<subject>/`, one complete grayscale PNG per instant named `<millis:09>.png`, plus `model`; smart regions SHALL remain under `strokes/<stroke-key>/`. The directory SHALL also contain a persistent `.analysis.lock`; writer-unique `.part-<pid>-<counter>` files SHALL exist only during or after interrupted publication, and readers and missing-time scans SHALL ignore them. Model changes and clearing SHALL occur only while holding the store's analysis lease. Recording another model SHALL clear formal masks before publishing the new model marker.

#### Scenario: Partial files are not masks

- **WHEN** the directory contains `000001000.png.part-42-7` but no `000001000.png`
- **THEN** 1000 ms is missing and mask lookup returns none

#### Scenario: Model changes under contention

- **WHEN** two writers want different models for one store
- **THEN** model selection, clear and new publications are serialized under one lease, so formal masks belong to one recorded model

---
### Requirement: Camera stabilization tracking

The system SHALL measure and cache motion under `<project>/cache/stabilize/<media-key>-v<version>/motion` as before. Measurement publication SHALL hold that store's analysis lease, reopen the latest formal motion after acquiring it, merge the newly measured span, write a writer-unique partial and atomically replace `motion`. Missing-range decisions SHALL be recomputed under the lease. The final formal file SHALL never lose a covered range published by an earlier writer.

#### Scenario: Concurrent disjoint measurements

- **WHEN** two registries request disjoint source ranges of the same media concurrently
- **THEN** the second writer reloads the first writer's formal motion under the lease and the final motion covers both ranges

#### Scenario: Shared partial name is impossible

- **WHEN** two writers prepare motion output for one store
- **THEN** they use different partial paths and neither rename can move the other's in-progress bytes
