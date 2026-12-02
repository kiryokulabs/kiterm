# Local AI usage dashboard

**Cmd+J** toggles a resizable, non-modal, full-window panel immediately above the
system footer. It is independent of panes/workspaces and does not restart shells
or capture ordinary terminal input. Filters select tool and Today/7 days/30 days/
calendar year. Activity (heatmap/daily chart) and models use two columns when
at least 1160px of panel content width is available, stacking otherwise. Provider
cards show only name, detection status and usage bar. Scroll vertically for model
details, horizontally within each section at narrow widths.

The activity calendar is a **contribution heatmap**: every day of the selected
year, including leap days, has a cell. Color represents recorded tokens or usage
records; hover gives exact counts in the computer's local timezone. Future days
are muted. Empty days mean no records found, not confirmed absence of activity.
The separate token bar chart uses exactly the selected Today/7 days/30 days/Year
interval for the selected tool, and labels its start/end dates. Changing year
selects Year; choosing a rolling preset returns to the current year.

## Sources

| Client | Local source | Metrics |
|---|---|---|
| Codex | CODEX_HOME or ~/.codex, sessions + archived_sessions JSONL | Per-response token_usage_record or cumulative token_count deltas; turn_context model; historical rate_limits snapshots when recorded |
| Claude Code | CLAUDE_CONFIG_DIR or ~/.claude/projects JSONL | Assistant input/output/cache/model; synthetic error messages excluded |
| OpenCode | OPENCODE_DB, otherwise XDG_DATA_HOME or ~/.local/share/opencode | Read-only opencode.db message metrics, or legacy storage/message JSON if no DB; model/backend/cache/reasoning/reported cost |
| GitHub Copilot | COPILOT_HOME or ~/.copilot/session-state | Persisted assistant.usage events only, if present; normally ephemeral, so history may be unavailable |
| Cursor | Platform user-data directory / ~/.cursor evidence | Detection only; no supported local account/model-usage ledger implemented |
| Antigravity | agy / antigravity CLI, macOS Antigravity.app; platform user-data directory, ~/.antigravity, ~/.gemini/antigravity or ~/.gemini/antigravity-cli evidence | Detection only; no compatible local usage/quota reader implemented |

CLI executables and known macOS apps are detected, as are Copilot Xcode/VS Code
installation markers. A data directory alone is labelled local data, not an
installed executable. Linux XDG paths must be absolute. macOS Cursor data is in
~/Library/Application Support/Cursor; Linux uses XDG_CONFIG_HOME/Cursor or
~/.config/Cursor. Installation evidence is sampled when the collector starts;
restart Kiterm after installing a new client.

Antigravity checks agy (including ~/.local/bin) and the older antigravity launcher,
plus /Applications/Antigravity.app and ~/Applications/Antigravity.app. Its platform
data directory is ~/Library/Application Support/Antigravity on macOS and
XDG_CONFIG_HOME/Antigravity (otherwise ~/.config/Antigravity) on Linux.
Data directories alone do not prove an active installation. Antigravity's binary
conversation/protobuf files, MCP configuration and authentication are not read;
without a compatible ledger it shows no usage records, never a fabricated quota.

## Honest metrics

**Local share** is the proportion of recorded tokens, not subscription quota,
remaining credits, context utilization or account-wide billing. The simplified
provider cards do not display account quotas or source explanations. The collector
still retains real Codex rate-limit snapshots when present; those are historical
observations, never live account queries.

Input totals include cache; output includes reasoning where reported separately.
Cache/reasoning columns are subsets, not extra tokens. Missing fields contribute
no recorded tokens, not proof of zero real consumption. Claude message IDs, Codex
response IDs/cumulative samples and OpenCode message IDs are deduplicated.
OpenCode traffic using github-copilot stays attributed to OpenCode, with backend
shown, rather than counted again as Copilot.

Only OpenCode's reported cost is used, including real zero values. It is not an
invoice or price estimate; * means partial cost coverage. Record/session counts
describe local logs, not guaranteed billable requests.

## Privacy and performance

- Lazy collection starts when a panel is first shown. One background worker serves
  all windows. Visible panels refresh every 60 seconds, or through Refresh.
- JSON/JSONL files can contain conversations. Kiterm reads those files but retains
  only metric fields/identifiers in memory; it does not display/transmit prompts
  or code, and creates no persistent copy of the logs.
- No auth/config/token files, keychain access, external requests, telemetry or AI
  CLI execution. No new third-party Rust packages; existing chrono/serde_json reused.
- File size/mtime cache avoids reparsing unchanged histories. A large first scan
  can take seconds but never runs on the UI/event thread.
- OpenCode uses optional system SQLite (macOS libsqlite3, Linux libsqlite3.so.0/.so),
  dynamically loaded. Only allowlisted usage columns are queried read-only, with
  500ms busy timeout/cancellation. No user DB is created or modified. Missing
  SQLite, unsupported schema or busy database shows unavailable.
- Directory symlinks are not traversed. Limits: 4 MiB per JSONL record, 24 directory
  levels/20,000 files per source, 200,000 SQLite messages. Oversized, malformed,
  unreadable, mixed-format or counter-reset sources raise coverage warnings.
  Mixed old/new Codex logs prefer new per-response records, so legacy prefixes may
  be omitted. Deleted logs disappear on refresh. No cross-device billing audit.

## Custom shortcuts

The central action is toggle_ai_usage (alias toggleAiUsage). Defaults include
Cmd+J; exact old saved defaults migrate. Explicit custom TOML shortcut lists stay
intact. Add this entry in Settings → Shortcuts, or append to config.toml and reload
with Cmd+Shift+, if you maintain a custom list:

    [[keybindings]]
    shortcut = "Cmd+J"
    action = "toggle_ai_usage"

Do not replace other entries. The dispatcher rejects shortcut conflicts; the
action can be remapped. Normal J and Ctrl+J are not application shortcuts.

## Validation

Tests cover parser formats/deduplication, cumulative counters, actual zero costs,
malformed/oversized logs, cache changes/deletion, symlink isolation, leap years/
weekday alignment, full-window geometry above the footer, Cmd+J routing and real
PTY input/session survival across workspace changes.

Opt-in read-only local scan, printing aggregates only:

    cargo test -p kiterm-platform --lib ai_usage::tests::live_local_usage -- --ignored --nocapture

Desktop checklist: Cmd+J; wait for initial scan; inspect tool/source details;
hover calendar cells; change year/metric/filter; scroll to models; resize
panel/window; try another native window; type into split shells; close/reopen.
Automated/headless checks do not substitute for manual desktop acceptance.

Primary references:
- [Codex source](https://github.com/openai/codex/tree/main/codex-rs)
- [Claude Code monitoring](https://code.claude.com/docs/en/monitoring-usage)
- [OpenCode data paths](https://opencode.ai/docs/cli/providers/)
- [Antigravity CLI and default binary location](https://antigravity.google/docs/cli/tutorial)
- [Copilot usage and ephemeral events](https://docs.github.com/en/copilot/how-tos/copilot-sdk/features/usage-and-billing)

Local schemas were also inspected. JSONL formats are not stable billing APIs;
upstream format changes may need future adapter updates.
