# CPU and memory: conservative first pass

Baseline: 179aad9. No dependencies, shortcuts, persistence schema, history limits
or process lifecycle settings changed. Hidden shells continue to run and their
output is parsed; no history is trimmed automatically.

## Changes

- A visible terminal shares one immutable grid snapshot until output, resize,
  selection/search, scrolling, focus or configuration changes invalidate it.
  Cursor blink/visibility is paint-only. Reapplying identical settings is a no-op.
- Hidden tabs/workspaces/zoomed-away panes release this derived cache, never their
  emulators/history. Minimized windows skip pane painting and rebuild on restore.
- PTY output wakeups coalesce until the UI polls the session. Ordinary hidden
  output does not request GUI frames; protocol replies and titles still notify,
  and EOF always wakes. Notification callbacks run after releasing the emulator
  lock. Previously ignored notifications no longer occupy the event queue.
- Footer samples are published once per collection as an immutable shared vector,
  rather than deep-copying 60 samples on every frame and for every window.
- On macOS a small stack-based executable-path check skips SSH argv inspection
  for ordinary local shells/jobs. Denied checks fall back to the existing reader;
  SSH destinations still refresh at the previous cadence, without PID/TTL caches.
- AI provider cards share the same all-provider total rather than rescanning
  all records once per card. Filters/date semantics/data collection unchanged.

## Validation

Automated tests assert 1000 identical snapshot requests share one allocation,
then test invalidation for output/search/selection/scroll/resize/palette/focus.
100 unchanged application frames preserve that cache; tab/workspace/zoom and
minimization changes release it and restore current contents without restarting.

A real PTY test verifies hidden output is retained with zero visual wakeups,
hidden cursor-position queries still receive replies, a 64 KiB output burst has
one pending wake, and hidden process EOF still wakes. Footer sample reads are
also pointer-shared. Existing shell, Unicode, selection, find, SSH, persistence
and layout tests remain enabled.

Optional isolated microbenchmark (real /bin/sh login PTY; no AI/Git history collection):

    cargo test -p kiterm-terminal benchmark_snapshot_reuse --offline -- --ignored --nocapture

One debug run, 500 snapshots of a quiet 120x40 grid: shared-cache requests 18 us;
forced rebuilds 368.8845 ms. This measures only the snapshot construction path,
not full rendering, overall CPU, latency, RSS or a release-performance guarantee.

## Deliberate limits

- Clock/metrics remain live: their periodic work is not eliminated. This is not
  a promise of zero CPU, nor damage-only GPU rendering.
- Only one derived snapshot per visible terminal is retained; keeping that cache
  can raise steady-state memory slightly while eliminating repeated allocations.
  Filled terminal history and child-process memory remain real costs.
- The 10,000-line default is still per terminal; there is no new global memory
  cap, compression, silent eviction or automatic history reduction.
- Full AI aggregation caching, async persistence, shared PTY event runtimes and
  reduced metadata sampling are deferred rather than mixed into this pass.
- Native macOS/Linux visual, real idle CPU/RSS and many-terminal load profiling
  still need separate acceptance; an isolated microbenchmark is not a substitute.
