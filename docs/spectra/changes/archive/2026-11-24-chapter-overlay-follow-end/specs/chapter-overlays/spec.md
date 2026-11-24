## MODIFIED Requirements

### Requirement: Timing like any clip

A chapter overlay clip SHALL be moved, trimmed, split, removed and rippled by the clip-timing rules as any clip on a lane that is not the main lane: it SHALL NOT be a main-lane candidate, it SHALL follow a main-lane ripple under linkage as other lanes' clips do, and it SHALL NOT be deleted merely for lying inside a removed range as a title is. After a successful RemoveClips with ripple and linkage enabled removes a Video or Image clip from the pre-edit main lane, all remaining chapter overlays SHALL have their end capped at the latest end of remaining Video or Image clips on that same lane, after existing ripple shifts. This cap SHALL NOT extend a shorter overlay or alter its start. Overlays whose capped span is shorter than MIN_CLIP_DURATION, and all overlays when that lane has no remaining Video or Image, SHALL be removed. This adjustment SHALL belong to the same undo step as the removal; undo SHALL restore the original clips and markers together. Other edits SHALL retain their existing behavior. A split SHALL give two clips with the same style, each drawing the timeline's chapters over its own span.

Evidence: concat-project/src/model.rs `ClipKind::is_visual`, concat-project/src/chapter_overlay.rs:107-120; tests concat-project/src/chapter_overlay.rs `it_is_placed_over_the_picture_across_the_edit`, `a_split_gives_two_overlays_with_one_look`, `a_ripple_delete_on_the_main_lane_moves_the_chapters_under_the_overlay`

#### Scenario: Split keeps the look

- **WHEN** a chapter overlay clip is split at 5 s
- **THEN** both parts are chapter overlay clips with the same style, and the frames either side of 5 s show the same bar


#### Scenario: Main-lane ripple deletion shortens stored overlays

- **WHEN** the middle 4-second picture of a linked 12-second main lane is removed with ripple and a chapter overlay spans 0–12 seconds
- **THEN** the overlay is stored as 0–8 seconds, and with no other longer clips the timeline duration is 8 seconds

##### Example: Caps do not extend short overlays

| Shifted overlay span | Remaining main picture end | Result |
| --- | --- | --- |
| 0–12 | 8 | 0–8 |
| 0–6 | 8 | 0–6 |
| 9–12 | 8 | removed |

#### Scenario: All main pictures removed with undo

- **WHEN** a linked ripple deletion removes every picture from the pre-edit main lane while chapter overlays and an upper-lane picture remain
- **THEN** all chapter overlays are removed, the upper-lane picture is not removed by the overlay adjustment, and one undo restores footage, overlays and markers

#### Scenario: Non-triggering edits retain prior behavior

- **WHEN** deletion has ripple disabled, linkage disabled, removes pictures only from another lane, or removes no existing picture
- **THEN** this overlay end cap is not applied

#### Scenario: Save and reopen preserves the adjustment

- **WHEN** a project is saved and reopened after a qualifying deletion or its undo
- **THEN** its stored overlay spans and presence match the edited or restored state

