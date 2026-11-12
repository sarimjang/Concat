# mac-quit-asks: human-verify (2026-11-12)

Build: `src/target/quick/concat` at a7d4fc7c, started by `verify-concat window start --run-id mac-quit` under a scratch HOME. The journey `.claude/skills/verify-concat/features/journeys/mac-quit-export.json` started a 5-minute 1080p export through the window's API, and 10 more were queued behind it.

| Step | Result | Source |
| --- | --- | --- |
| Press ⌘Q while exports run | The confirmation was shown | User answer "All as expected"; log 08:15:35 `close: export jobs run or wait, asking first` |
| Cancel | The window stayed open | User answer |
| Quit from the Dock | The confirmation was shown again | Log 08:15:46, same line |
| Confirm | The app quit | Log 08:15:51 `leaving though 6 export job(s) run or wait, as asked` … `event loop exiting; leaving`; the process exited |
| Press ⌘Q with nothing exporting | Not checked by hand | The answer for that case is `reply(Some(false))` = NSTerminateNow (unit test `the_reply_cancels_only_when_it_asked`); this path is unchanged from before |

The hook installed: the log has no `will not ask` line.
