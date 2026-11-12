## MODIFIED Requirements

### Requirement: Window asks before quitting while exports run

The system SHALL, when the person closes the window by one of the window's own ways out (the title bar's close, the system's close request, the close-window menu item, the version switch), first check the window's shared `Exporter` slot: if a job (an export or a consolidation, started by the window or by an API) holds it or jobs are queued on it, the window shows a confirmation that names how many would stop, keeps the window shown, and does nothing else until it is answered. Cancelling the confirmation leaves the window, the project and every job as they were. Confirming finishes the way out that was interrupted as it runs without jobs: the project is saved and released (a save that fails still leads to the existing quit-without-saving confirmation), the window is hidden, the app quits, and for a version switch whose new build is in place Concat is started again. Cancelling a version switch keeps the app running and shows a notice that the update finishes when Concat is restarted (new build in place) or quit (installer waiting). With nothing holding the slot and nothing queued, closing behaves as before with no extra confirmation. On a Mac, the system's terminate (⌘Q, the Dock's Quit, a logout) SHALL go through the same check as the close-window menu item: with jobs running or queued it SHALL be refused and the confirmation shown, and confirming it SHALL close as that menu item does; with none, or when the window is in the middle of handling another event, the app SHALL quit at once as before. When the hook cannot be installed (the windowing library's application delegate class is not found), the app SHALL log it and quit at once on terminate as before. The operating system ending the app by force SHALL show no confirmation.

Evidence: concat/src/studio.rs:2456-2486, concat/src/studio/edit.rs:113-135, concat/src/lib.rs:200-216, concat/src/panes/settings.rs:1170-1190, concat/locales/en.json, concat/src/quit_mac.rs:1-118, concat/src/lib.rs:340-343

#### Scenario: AI export running

- **WHEN** an export started through the API is rendering and the person clicks the window's close button
- **THEN** a confirmation says that one export would stop, and the window stays open with the export running until it is answered

#### Scenario: Keep exporting

- **WHEN** the confirmation is shown and the person cancels it
- **THEN** the window stays open, the project stays open, and the export goes on

#### Scenario: Quit anyway

- **WHEN** the confirmation is shown for one running and two queued exports and the person confirms
- **THEN** the close goes on as without exports, and all three exports end

#### Scenario: Version switch resumes after confirming

- **WHEN** an update has replaced the app on disk while an export runs, the switch asks to quit, and the person confirms the export confirmation
- **THEN** the app quits and Concat is started again, as without exports

#### Scenario: Version switch cancelled

- **WHEN** the same switch asks to quit and the person cancels the export confirmation
- **THEN** the app keeps running with the export, and a notice says the update finishes when Concat is restarted

#### Scenario: Nothing exporting

- **WHEN** no job holds the slot and none is queued and the person closes the window
- **THEN** no export confirmation is shown

#### Scenario: ⌘Q while exporting on a Mac

- **WHEN** one export is rendering and the person presses ⌘Q, then cancels the confirmation, then quits from the Dock and confirms
- **THEN** after ⌘Q the app stays open with the confirmation naming one export; after cancelling, the export goes on; after confirming, the project is saved and the app quits

#### Scenario: ⌘Q with nothing exporting on a Mac

- **WHEN** no export runs or waits and the person presses ⌘Q
- **THEN** the app quits at once with no confirmation, saving the project as before

#### Scenario: The delegate class is missing

- **WHEN** the hook is installed in a process where the application delegate class `WinitApplicationDelegate` does not exist
- **THEN** installing reports that it did nothing, and terminate behaves as before
