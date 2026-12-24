## Purpose

Let a composed body place its Pictures on a surface owned by its caller, by adding one surface-reference parameter type. This delta only adds that type and the matching composition-item output declaration; it does not change any node-v1 schema, existing canonical encoding or publication rule.

## ADDED Requirements

### Requirement: Surface reference parameters
Definitions SHALL be able to declare a `surfaceRef` parameter whose value is a caller-owned composition-surface. Its default SHALL be the explicit `unbound` value, and no other parameter type SHALL accept `unbound`. Only `compound.repeat@1` SHALL bind it, and only to a SurfaceRef for a surface declared by the calling definition itself; a child call's surface, an enclosing `surfaceRef` parameter, a literal or an omitted binding SHALL be refused rather than inferred. `compound.call@1` and `compound.timedCall@2` SHALL refuse a definition that declares one. Inside the body the reference SHALL be usable only as the target of `picture.place`, and its target binding SHALL be a node output, not a direct parameter reference. A body SHALL declare such an output as `compositionItem` naming the parameter; that target SHALL be substituted and checked against the actual qualified surface at every occurrence. A list SHALL not be a definition output. A definition declaring a `surfaceRef` parameter SHALL be publishable and packageable but SHALL be refused as a prepared root. Existing definitions SHALL keep their canonical bytes and digests, and `compound.call@1` SHALL keep its existing binding forms. Refusal as a root SHALL occur at preparation, not in the validation shared with publication and child definitions.

#### Scenario: Repeat body targets its caller's surface
- **WHEN** a body declares a `surfaceRef` parameter, places its Tile on that parameter with `picture.place`, and `compound.repeat@1` binds the caller's 240 by 100 surface with count 2
- **THEN** both resulting items SHALL carry the caller's qualified surface as target while each Tile Picture keeps its own index-qualified source surface

##### Example: Two Tiles on one parent
- **GIVEN** Tile is 100 by 100, gain is 120 px, offset is 0 px and position x is index times gain plus offset
- **WHEN** the repeat list is resolved
- **THEN** the items SHALL be ordered with x = 0 and x = 120 on the same 240 by 100 target

#### Scenario: Missing or misused surface binding
- **WHEN** a repeat omits the `surfaceRef` binding, supplies a literal, a surface produced by a child call or an enclosing parameter for it, a `compound.call@1` or `compound.timedCall@2` targets a definition declaring one, or a body uses it as a rectangle, text, composite or dimension surface
- **THEN** the whole graph SHALL be refused with a located diagnostic and no snapshot SHALL be created

#### Scenario: Two surface parameters stay distinct
- **WHEN** a body declares two `surfaceRef` parameters and its output names one of them while its `picture.place` targets the other
- **THEN** validation SHALL refuse the mismatch; when they agree, each repeat SHALL substitute only the named parameter

#### Scenario: Unbound is not a general default
- **WHEN** a scalar, color or surface-dimension parameter declares `unbound` as its default, or a `surfaceRef` parameter declares any other default
- **THEN** validation SHALL refuse the definition

#### Scenario: Existing digests are unchanged
- **WHEN** definitions covering the seven node-v1 kinds, all three previous parameter types, both previous parameter values and all four previous output types are encoded
- **THEN** their canonical bytes and definitionDigest SHALL equal the values recorded from the code before this type existed

#### Scenario: Surface-parameterised root
- **WHEN** a caller prepares a definition that declares a `surfaceRef` parameter as the root
- **THEN** preparation SHALL return a located diagnostic, while publication and package reopen of the same definition SHALL still succeed
