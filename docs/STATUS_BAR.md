# System metrics footer

Every window has a 24-logical-pixel status strip across its bottom edge. It uses
the selected theme's header/divider colors, plus small blue CPU, magenta GPU,
green RAM and amber disk meters. Sparklines show up to 60 real samples on a fixed
0–100% scale; they are not generated animations. Hover for definitions and RAM/disk
quantities in GiB. The right-hand clock reads the computer's local time every second.

## What is measured

These are **system-wide**, not Kiterm-process metrics:

- **CPU:** macOS: deltas of aggregate user/system/nice/idle Mach ticks. Linux:
  `/proc/stat` aggregate line, idle = idle + iowait, guest fields excluded from the
  total because the kernel already counts them under user. Both normalized to
  0–100% across all cores. The first usable CPU value requires two samples.
- **GPU:** macOS: `IOAccelerator` → `PerformanceStatistics` → `Device Utilization %`,
  read directly through IOKit/CoreFoundation. Linux: the busiest of
  `/sys/class/drm/card*/device/gpu_busy_percent` (amdgpu), else NVML
  `nvmlDeviceGetUtilizationRates` from `libnvidia-ml.so.1` via dlopen (proprietary
  driver). Intel has no unprivileged utilization ABI, so it shows — like any missing
  or inaccessible counter, never a fabricated 0%.
- **RAM:** macOS: physical internal pages minus purgeable pages, plus wired and
  compressor pages, divided by physical memory. Linux: `MemTotal − MemAvailable`
  from `/proc/meminfo` (kernels without MemAvailable approximate with free +
  buffers + cached + reclaimable slab). Reclaimable file cache and swap are not
  counted as used RAM. This is not a memory-pressure or per-process-memory percentage.
- **DISK:** capacity unavailable to the current user on the system filesystem `/`,
  calculated from `statfs`/`statvfs` total blocks and available blocks. Includes
  reserved/snapshot/APFS shared space; it is **capacity, not read/write activity or
  speed**. External workspace volumes are not selected automatically.
- **Clock:** local `chrono::Local` wall time, not a hardcoded offset/UTC or the PTY's
  timezone. It continues repainting even without workspaces or running shells.

A root-owned worker samples native counters about once per second, retaining at
most 60 snapshots. Extra windows receive the same history; creating/switching
workspaces or tabs does not spawn collectors. OS queries run outside the UI thread
and outside the history lock. Shutdown signals the worker and releases native
ports/CoreFoundation/IOKit objects. No shell command, sudo, powermetrics, async
runtime or dependency on btop is used by the application.

Counter failures create gaps. Samples older than five seconds are treated as
unavailable rather than showing old values as current. The footer remains read-only:
hovering/clicking it never routes terminal input or changes the active pane. It
reserves only its own height, resizes PTY grids through the existing layout path,
and keeps toasts above the strip. Terminal opacity does not fade the footer.

## Platform scope and validation

Native CPU/RAM/disk/GPU collection is implemented for macOS. The portable UI/data
interface builds independently of the native module. Battery/network readers
also exist for Linux (details below); CPU/GPU/RAM/disk counters remain unavailable
there. Linux hardware execution is not claimed as tested in this environment.

A real-counter check is opt-in:

```sh
cargo test -p kiterm-platform live_macos_metrics -- --ignored --nocapture
```

It passed locally with real CPU, GPU, RAM and filesystem-capacity readings.
Regular tests cover wrapping/idle CPU deltas, bounded history, stale/missing/zero
values, driver property validation, shutdown, footer sizing/graphs/minimum width,
local clock scheduling and preserving a functional real shell session.

Compatibility finding: current libc includes extra VM-statistics fields that this
kernel does not return (104 requested words versus a supported 40-word prefix).
The collector validates the returned prefix through every field it consumes,
rather than rejecting valid older kernel replies or reading missing fields as zero.

No native desktop screenshot/manual visual acceptance is claimed. See the local
checklist in [VALIDATION.md](VALIDATION.md).

References:
- [Apple XNU Mach VM statistics definitions](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/vm_statistics.h)
- [sysinfo's native macOS memory accounting](https://github.com/GuillaumeGomez/sysinfo/blob/master/src/unix/apple/system.rs)
- [btop's macOS collector, behavioral reference](https://github.com/aristocratos/btop/blob/main/src/osx/btop_collect.cpp)

## Responsive layout and computer information

The strip is divided at its exact center, before padding: metrics own the left
50%, computer/network information owns the right 50%. Compact windows retain all
four metric labels, percentages and small level bars, hiding sparklines first.
Graphs return automatically when each metric has room, using the space after
the left-aligned label/percentage instead of a fixed-width chart. Metadata abbreviates its
labels and date (day/month + hour/minute); full date/time is available on hover.
Long IPv6 addresses use an ellipsis with their complete address in the tooltip.
The supported minimum native window width is 640 logical pixels.

The right half shows:
- **Region:** the configured region (e.g. ES), from CoreFoundation locale on macOS,
  or LC_ALL/LC_MESSAGES/LANG territory on Linux (C/unknown locales show —).
  Shown without a label at the far right: **ES · date · time**, after the local IP.
  This is **not physical location**: changing region settings does not move you.
- **LAN / L:** a usable local interface address from getifaddrs. Prefer the native
  SystemConfiguration primary interface, then physical interfaces; prefer IPv4
  within the chosen priority. Loopback/link-local/multicast are excluded. Hover
  for the interface name. With no usable interface it shows —.
- **Date/time:** computer-local wall clock; wide format includes year and seconds.

Public IP is omitted entirely when unavailable (currently there is no public-IP
collector). A NAT/VPN Internet egress address cannot reliably be derived from
local hardware alone.

Region/interface information refreshes about every five seconds in the existing
worker, not on the UI thread. No new package, shell command, external network
request or IP persistence was introduced. Linux reads its host snapshot each
sampling cycle using native addresses, /proc routes and local sysfs files.

Explicit native host check:

```sh
cargo test -p kiterm-platform live_host_configuration -- --ignored --nocapture
```

Local validation read the configured region and an actual en0 IPv4 address.
Automated geometry/text tests cover widths 640, 641, 756, 960, 1180 and 1920,
exact halves, 100% label/value spacing, full/compact dates and long IPv6 ellipsis.
Physical-country detection and public-IP discovery are **not implemented** under
the no-external-query constraint.


## Battery, traffic and connection type (macOS / Linux)

The right half begins with battery/power (when a battery exists), connection type
and interface receive/send rates, followed by local IP and region/date/time.

- **Battery/power:** wide example `BAT 76% AC`; compact `76%+` for external
  power, `76%-` for battery power, `76%?` if supply is unknown. A 2px progress
  line below the battery text shows its real level, matching the metric tracks.
  It is green above 50%, yellow from 20% through 50%, and red below 20%;
  unknown levels show only a faint track. Hover distinguishes
  charging, discharging, full and plugged-in/not-charging states. No battery means
  no battery field. On multiple system batteries, the first reported/sorted battery
  is used, not an unweighted invented total. Peripheral batteries are excluded.
- **Traffic:** `↓2.4M/s ↑180.0K/s`, compact `↓2M ↑180K`. Decimal B/K/M/G
  represent bytes / 1,000 / 1,000,000 / 1,000,000,000. Compact units are also per
  second. This is actual traffic on the selected interface, not Internet speed,
  per-process traffic, nor an aggregate of VPN and physical interfaces.
- **Connection:** Wi-Fi / Ethernet, or a supported native cellular/tunnel type.
  Unknown types are labeled Network, never guessed as Wi-Fi from an en0 name.
  Linux identifies Wi-Fi via sysfs wireless/phy80211, tunnels via tun_flags and
  physical Ethernet via link type. Other virtual/unsupported types show Network.
  A usable interface does not guarantee Internet connectivity.
- **Narrow windows:** abbreviate status/date, retain the exact half-width split,
  and ellipsize IP/status if necessary. Hover provides complete details.

macOS uses IOPowerSources, SCNetworkInterface and NET_RT_IFLIST2 native APIs.
IFMIB_IFDATA was tried but returned EPERM on this machine; the routing snapshot
works without special privileges. Message bounds/version are checked before
reading unaligned 64-bit counters. Battery/host metadata refreshes about every
five seconds; byte counters are read each one-second sampling cycle.

Linux uses /sys/class/power_supply, /sys/class/net/<iface>/statistics and
getifaddrs with /proc/net/route (IPv6 default-route fallback). Missing/permission-
denied/unsupported files yield unknown values, without root, subprocesses or
external daemons. Native adapters are isolated by target_os. The already-used libc
dependency is shared; no new package or external service was introduced.

Rates use actual monotonic elapsed time. The first reading, missing counters,
interface changes, counter decreases or gaps over five seconds show — and reset
the baseline; genuine zero traffic shows zero. All windows share one sampler.

Validation: native macOS checks read a real battery/power state, Wi-Fi interface,
64-bit counters and a receive/send-rate sample. Linux ABI readers have fixture
tests (capacity/status/online/presence, routes, locale, interface markers and
64-bit statistics), run on macOS. Full Linux cross-check was blocked by uncached
fontconfig-parser and the environment has only the macOS Rust target. No Linux
desktop/hardware execution or native visual acceptance is claimed.

References:
- [Apple power-source description](https://developer.apple.com/documentation/iokit/1523867-iopsgetpowersourcedescription)
- [Apple network interface types](https://developer.apple.com/documentation/systemconfiguration/network-interface-types)
- [Linux power-supply ABI](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-class-power)
- [Linux interface statistics](https://kernel.org/doc/html/v6.8/networking/statistics.html)
