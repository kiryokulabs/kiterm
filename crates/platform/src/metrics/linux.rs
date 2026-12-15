//! Local Linux ABI readers. No command execution, daemon, HTTP or privileges.
use super::{Battery, BatteryState, Connection};
use std::{
    ffi::{c_void, CStr, CString},
    fs,
    mem::MaybeUninit,
    path::Path,
    ptr,
    time::{Duration, Instant},
};

/// Host/network topology rarely changes; rescan it on the macOS cadence.
const HOST_TTL: Duration = Duration::from_secs(5);

#[cfg(any(target_os = "linux", test))]
pub(super) struct Sampler {
    traffic: super::NetworkTracker,
    host: super::HostInfo,
    host_sampled: Instant,
    /// busy/total jiffies of the previous /proc/stat read.
    previous_cpu: Option<(u64, u64)>,
    nvidia: Option<Nvml>,
}
#[cfg(any(target_os = "linux", test))]
impl Sampler {
    pub fn new() -> Self {
        Self {
            traffic: super::NetworkTracker::default(),
            host: host(),
            host_sampled: Instant::now(),
            previous_cpu: None,
            nvidia: Nvml::open(),
        }
    }
    pub fn sample(&mut self) -> super::SystemSample {
        if self.host_sampled.elapsed() >= HOST_TTL {
            self.host = host();
            self.host_sampled = Instant::now();
        }
        let counters = self
            .host
            .interface
            .as_deref()
            .and_then(|name| counters(Path::new("/sys/class/net"), name));
        let network = self
            .traffic
            .update(self.host.interface.as_deref(), counters, Instant::now());
        let current = read("/proc/stat").and_then(|stat| cpu_totals(&stat));
        let cpu = self
            .previous_cpu
            .zip(current)
            .and_then(|(old, now)| cpu_delta(old, now));
        self.previous_cpu = current;
        super::SystemSample {
            host: self.host.clone(),
            network,
            battery: battery(Path::new("/sys/class/power_supply")),
            cpu_percent: cpu,
            gpu_percent: self.gpu(),
            memory: read("/proc/meminfo").and_then(|info| memory_usage(&info)),
            disk: statvfs_usage(Path::new("/")),
            sampled_at: Instant::now(),
        }
    }
    /// amdgpu exposes busy percent through sysfs; proprietary NVIDIA drivers
    /// only through NVML. Intel offers no unprivileged counter: absent beats fake.
    fn gpu(&mut self) -> Option<f32> {
        amd_utilization(Path::new("/sys/class/drm"))
            .or_else(|| self.nvidia.as_mut().and_then(Nvml::utilization))
    }
}
fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}
/// Aggregate "cpu " row: user nice system idle iowait irq softirq steal …
/// Guest time is already counted inside user by the kernel, so only the first
/// eight fields enter the total; idle time is idle + iowait.
fn cpu_totals(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().find(|line| line.starts_with("cpu "))?;
    let values: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(|field| field.parse().ok())
        .collect::<Option<_>>()?;
    let idle = *values.get(3)? + values.get(4).copied().unwrap_or_default();
    let total = values.iter().copied().sum::<u64>();
    (total > 0).then(|| (total - idle, total))
}
/// Counter resets (reboot, wrap) yield None instead of a bogus spike.
fn cpu_delta(previous: (u64, u64), current: (u64, u64)) -> Option<f32> {
    let busy = current.0.checked_sub(previous.0)?;
    let total = current.1.checked_sub(previous.1)?;
    (total > 0).then(|| (busy as f64 / total as f64 * 100.0) as f32)
}
/// MemTotal − MemAvailable; kernels without MemAvailable approximate with
/// free + buffers + cached + reclaimable slab.
fn memory_usage(meminfo: &str) -> Option<super::Usage> {
    let field = |name: &str| {
        meminfo
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|value| value.parse::<u64>().ok())
            .map(|kib| kib.saturating_mul(1024))
    };
    let total = field("MemTotal:")?;
    let available = field("MemAvailable:").or_else(|| {
        let free = field("MemFree:")?;
        Some(
            free + field("Buffers:").unwrap_or_default()
                + field("Cached:").unwrap_or_default()
                + field("SReclaimable:").unwrap_or_default(),
        )
    })?;
    let used = total.saturating_sub(available.min(total));
    (total > 0).then_some(super::Usage { used, total })
}
/// statvfs fields are platform word types (u32 on 32-bit, u64 on 64-bit);
/// widen through u128 without same-type-cast churn.
fn to_u64(value: impl Into<u128>) -> u64 {
    value.into().try_into().unwrap_or(u64::MAX)
}
/// Capacity used by the root filesystem, matching the macOS statfs method:
/// total blocks minus blocks available to the unprivileged caller.
fn statvfs_usage(path: &Path) -> Option<super::Usage> {
    let path = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let mut info = MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: NUL-terminated path and an ABI-correct writable output struct.
    if unsafe { libc::statvfs(path.as_ptr(), info.as_mut_ptr()) } != 0 {
        return None;
    }
    let info = unsafe { info.assume_init() };
    let block = to_u64(info.f_frsize.max(info.f_bsize));
    let total = to_u64(info.f_blocks).saturating_mul(block);
    let available = to_u64(info.f_bavail).saturating_mul(block);
    (total > 0).then_some(super::Usage {
        used: total.saturating_sub(available),
        total,
    })
}
fn amd_utilization(root: &Path) -> Option<f32> {
    let mut busiest: Option<f32> = None;
    for card in fs::read_dir(root).ok()?.filter_map(Result::ok) {
        if !card.file_name().to_string_lossy().starts_with("card") {
            continue;
        }
        let value = read(card.path().join("device/gpu_busy_percent"))
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| value.is_finite() && (0.0..=100.0).contains(value));
        if let Some(value) = value {
            busiest = Some(busiest.map_or(value, |previous| previous.max(value)));
        }
    }
    busiest
}
/// NVML via dlopen: present only with the proprietary driver. Never re-dlopen;
/// one init per sampler and per-device handles stay cached.
struct Nvml {
    handle: *mut c_void,
    shutdown: unsafe extern "C" fn() -> libc::c_int,
    utilization: unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> libc::c_int,
    devices: Vec<*mut c_void>,
}
#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: libc::c_uint,
    memory: libc::c_uint,
}
const NVML_SUCCESS: libc::c_int = 0;
/// Fetch a function symbol; the caller states its real C signature.
fn function<T: Copy>(handle: *mut c_void, name: &CStr) -> Option<T> {
    assert_eq!(
        std::mem::size_of::<*mut c_void>(),
        std::mem::size_of::<T>(),
        "not an ABI-sized function pointer"
    );
    // SAFETY: dlsym returns either null or a symbol address; function symbols
    // on Unix are pointer-sized, and callers supply the published signatures.
    unsafe {
        let address = libc::dlsym(handle, name.as_ptr());
        (!address.is_null()).then(|| std::mem::transmute_copy::<*mut c_void, T>(&address))
    }
}
impl Nvml {
    fn open() -> Option<Self> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        // SAFETY: dlopen of constant NUL-terminated library names; every call
        // below is checked against NVML_SUCCESS before its output is used.
        unsafe {
            let mut handle = ptr::null_mut();
            for name in [c"libnvidia-ml.so.1", c"libnvidia-ml.so"] {
                handle = libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
                if !handle.is_null() {
                    break;
                }
            }
            if handle.is_null() {
                return None;
            }
            let cleanup = || {
                // SAFETY: shutdown/dlclose only release what this attempt created.
                if let Some(shutdown) =
                    function::<unsafe extern "C" fn() -> libc::c_int>(handle, c"nvmlShutdown")
                {
                    shutdown();
                }
                libc::dlclose(handle);
                None
            };
            let init: unsafe extern "C" fn() -> libc::c_int = function(handle, c"nvmlInit_v2")
                .or_else(|| function(handle, c"nvmlInit"))
                .or_else(|| function(handle, c"nvmlInit_v1"))?;
            let get_count: unsafe extern "C" fn(*mut libc::c_uint) -> libc::c_int =
                function(handle, c"nvmlDeviceGetCount_v2")
                    .or_else(|| function(handle, c"nvmlDeviceGetCount"))?;
            let get_handle: unsafe extern "C" fn(libc::c_uint, *mut *mut c_void) -> libc::c_int =
                function(handle, c"nvmlDeviceGetHandleByIndex_v2")
                    .or_else(|| function(handle, c"nvmlDeviceGetHandleByIndex"))?;
            let utilization: unsafe extern "C" fn(
                *mut c_void,
                *mut NvmlUtilization,
            ) -> libc::c_int = function(handle, c"nvmlDeviceGetUtilizationRates")?;
            let shutdown: unsafe extern "C" fn() -> libc::c_int =
                function(handle, c"nvmlShutdown")?;
            if init() != NVML_SUCCESS {
                return cleanup();
            }
            let mut count = 0;
            if get_count(&mut count) != NVML_SUCCESS || count == 0 || count > 64 {
                return cleanup();
            }
            let mut devices = Vec::new();
            for index in 0..count {
                let mut device = ptr::null_mut();
                if get_handle(index, &mut device) == NVML_SUCCESS && !device.is_null() {
                    devices.push(device);
                }
            }
            if devices.is_empty() {
                return cleanup();
            }
            Some(Self {
                handle,
                shutdown,
                utilization,
                devices,
            })
        }
    }
    fn utilization(&mut self) -> Option<f32> {
        let mut busiest: Option<f32> = None;
        for device in &self.devices {
            let mut value = NvmlUtilization::default();
            // SAFETY: device handle and struct come from the loaded NVML library.
            let status = unsafe { (self.utilization)(*device, &mut value) };
            if status != NVML_SUCCESS {
                continue;
            }
            let percent = value.gpu as f32;
            if (0.0..=100.0).contains(&percent) {
                busiest = Some(busiest.map_or(percent, |previous| previous.max(percent)));
            }
        }
        busiest
    }
}
impl Drop for Nvml {
    fn drop(&mut self) {
        // SAFETY: shutdown/dlclose release only resources this instance created.
        unsafe {
            (self.shutdown)();
            libc::dlclose(self.handle);
        }
    }
}
fn counters(root: &Path, name: &str) -> Option<(u64, u64)> {
    let root = root.join(name).join("statistics");
    Some((
        read(root.join("rx_bytes"))?.parse().ok()?,
        read(root.join("tx_bytes"))?.parse().ok()?,
    ))
}
fn battery(root: &Path) -> Option<Battery> {
    let mut supplies: Vec<_> = fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    supplies.sort();
    let online: Vec<_> = supplies
        .iter()
        .filter(|p| {
            read(p.join("type")).as_deref() != Some("Battery")
                && read(p.join("scope")).as_deref() != Some("Device")
        })
        .filter_map(|p| read(p.join("online"))?.parse::<u8>().ok())
        .collect();
    let external = if online.contains(&1) {
        Some(true)
    } else if online.is_empty() {
        None
    } else {
        Some(false)
    };
    for supply in supplies {
        if read(supply.join("type")).as_deref() != Some("Battery")
            || read(supply.join("scope")).as_deref() == Some("Device")
            || read(supply.join("present")).as_deref() == Some("0")
        {
            continue;
        }
        let percent = read(supply.join("capacity"))
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|p| p.is_finite() && (0.0..=100.0).contains(p));
        let state = match read(supply.join("status")).as_deref() {
            Some("Charging") => BatteryState::Charging,
            Some("Discharging") => BatteryState::Discharging,
            Some("Full") => BatteryState::Full,
            Some("Not charging") => BatteryState::NotCharging,
            _ => BatteryState::Unknown,
        };
        let on_ac = external.or(match state {
            BatteryState::Charging => Some(true),
            BatteryState::Discharging => Some(false),
            _ => None,
        });
        return Some(Battery {
            percent,
            on_ac,
            state,
        });
    }
    None
}
fn connection(root: &Path, name: &str) -> Connection {
    let path = root.join(name);
    if path.join("wireless").exists() || path.join("phy80211").exists() {
        Connection::Wifi
    } else if path.join("tun_flags").exists() {
        Connection::Tunnel
    } else if read(path.join("type")).as_deref() == Some("1")
        && !fs::canonicalize(&path)
            .ok()
            .is_some_and(|p| p.to_string_lossy().contains("/virtual/net/"))
    {
        Connection::Ethernet
    } else {
        Connection::Other
    }
}
fn default_interface(route: &str) -> Option<String> {
    route
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() < 8
                || fields[1] != "00000000"
                || fields[7] != "00000000"
                || u32::from_str_radix(fields[3], 16).ok()? & 1 == 0
            {
                return None;
            }
            Some((fields[6].parse::<u32>().ok()?, fields[0]))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, name)| name.into())
}
fn default_ipv6_interface(route: &str) -> Option<String> {
    route
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() != 10
                || fields[0] != "00000000000000000000000000000000"
                || fields[1] != "00"
                || fields[2] != "00000000000000000000000000000000"
                || fields[3] != "00"
                || fields[9] == "lo"
                || u32::from_str_radix(fields[8], 16).ok()? & 1 == 0
            {
                return None;
            }
            Some((u32::from_str_radix(fields[5], 16).ok()?, fields[9]))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, name)| name.into())
}
fn locale_region(locale: &str) -> Option<String> {
    let (_, territory) = locale.split_once('_')?;
    let territory = territory.split(['.', '@']).next()?;
    (territory.len() == 2 && territory.bytes().all(|b| b.is_ascii_alphabetic()))
        .then(|| territory.to_ascii_uppercase())
}
#[cfg(any(target_os = "linux", test))]
fn host() -> super::HostInfo {
    let primary = read("/proc/net/route")
        .and_then(|s| default_interface(&s))
        .or_else(|| read("/proc/net/ipv6_route").and_then(|s| default_ipv6_interface(&s)));
    let mut addresses = addresses();
    addresses.sort_by_key(|(name, ip)| {
        (
            primary.as_ref() != Some(name),
            ip.is_ipv6(),
            name.clone(),
            *ip,
        )
    });
    let selected = addresses.into_iter().next();
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty()));
    super::HostInfo {
        region: locale.as_deref().and_then(locale_region),
        local_ip: selected.as_ref().map(|(_, ip)| *ip),
        connection: selected
            .as_ref()
            .map(|(name, _)| connection(Path::new("/sys/class/net"), name)),
        interface: selected.map(|(name, _)| name),
    }
}
#[cfg(any(target_os = "linux", test))]
fn addresses() -> Vec<(String, std::net::IpAddr)> {
    use std::{
        net::{IpAddr, Ipv4Addr, Ipv6Addr},
        ptr,
    };
    let mut head = ptr::null_mut();
    // SAFETY: Native linked list owned until freeifaddrs at the end; all pointers
    // and address families checked before casting.
    unsafe {
        if libc::getifaddrs(&mut head) != 0 {
            return Vec::new();
        }
        let mut result = Vec::new();
        let mut next = head;
        while !next.is_null() {
            let entry = &*next;
            next = entry.ifa_next;
            let required = (libc::IFF_UP | libc::IFF_RUNNING) as u32;
            if entry.ifa_flags & required != required
                || entry.ifa_flags & libc::IFF_LOOPBACK as u32 != 0
                || entry.ifa_addr.is_null()
                || entry.ifa_name.is_null()
            {
                continue;
            }
            let ip = match (*entry.ifa_addr).sa_family as i32 {
                libc::AF_INET => IpAddr::V4(Ipv4Addr::from(u32::from_be(
                    (*entry.ifa_addr.cast::<libc::sockaddr_in>())
                        .sin_addr
                        .s_addr,
                ))),
                libc::AF_INET6 => IpAddr::V6(Ipv6Addr::from(
                    (*entry.ifa_addr.cast::<libc::sockaddr_in6>())
                        .sin6_addr
                        .s6_addr,
                )),
                _ => continue,
            };
            let usable = !ip.is_loopback()
                && !ip.is_unspecified()
                && !ip.is_multicast()
                && match ip {
                    IpAddr::V4(v) => !v.is_link_local() && v != Ipv4Addr::BROADCAST,
                    IpAddr::V6(v) => v.segments()[0] & 0xffc0 != 0xfe80,
                };
            if usable {
                result.push((
                    CStr::from_ptr(entry.ifa_name)
                        .to_string_lossy()
                        .into_owned(),
                    ip,
                ));
            }
        }
        libc::freeifaddrs(head);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "kiterm-linux-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn put(root: &Path, file: &str, value: &str) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value).unwrap();
    }
    #[test]
    fn sampler_tolerates_missing_native_files_and_never_blocks_on_network() {
        let mut sampler = Sampler::new();
        let sample = sampler.sample();
        assert!(sample.is_fresh());
    }
    #[test]
    fn cpu_totals_separate_idle_and_ignore_guest_double_counting() {
        // user nice system idle iowait irq softirq steal guest guest_nice
        assert_eq!(
            cpu_totals("cpu  100 10 50 800 20 5 5 5 guest ignored\ncpu0 1 2 3 4\n"),
            Some((175, 995))
        );
        // A kernel without iowait/steal columns still parses.
        assert_eq!(cpu_totals("cpu  100 0 100 800"), Some((200, 1000)));
        assert_eq!(cpu_totals("cpu  x y"), None);
        assert_eq!(cpu_totals("cpu0 1 2 3 4 5\n"), None);
        assert_eq!(cpu_totals("intr 123"), None);
    }
    #[test]
    fn cpu_delta_needs_growth_and_ignores_counter_resets() {
        assert_eq!(cpu_delta((0, 0), (30, 100)), Some(30.0));
        assert_eq!(cpu_delta((10, 100), (10, 100)), None); // no elapsed time: no invented value
        assert_eq!(cpu_delta((50, 100), (10, 60)), None); // busy > total on reset
        assert_eq!(cpu_delta((0, 10), (5, 10)), None); // no elapsed total
    }
    #[test]
    fn memory_prefers_available_and_falls_back_to_reclaimable_heuristic() {
        let full = "MemTotal:       16384 kB\nMemFree: 2048 kB\nMemAvailable:   8192 kB\nBuffers: 512 kB\nCached: 4096 kB\nSReclaimable: 256 kB\n";
        let usage = memory_usage(full).unwrap();
        assert_eq!(usage.total, 16384 * 1024);
        assert_eq!(usage.used, (16384 - 8192) * 1024);
        let old = "MemTotal:       16384 kB\nMemFree: 1024 kB\nBuffers: 1024 kB\nCached: 3072 kB\nSReclaimable: 1024 kB\n";
        let usage = memory_usage(old).unwrap();
        assert_eq!(usage.used, (16384 - 6144) * 1024);
        assert_eq!(usage.percent(), Some(62.5));
        assert!(memory_usage("MemFree: 1 kB").is_none());
        assert!(memory_usage("MemTotal: garbage kB").is_none());
        let inverted = "MemTotal: 100 kB\nMemAvailable: 400 kB\n";
        assert_eq!(memory_usage(inverted).unwrap().used, 0);
    }
    #[test]
    fn amd_gpu_reads_only_card_devices_and_the_busiest_percentage() {
        let dir = fixture();
        assert!(amd_utilization(&dir).is_none());
        put(&dir, "card0/device/gpu_busy_percent", "37\n");
        put(&dir, "card1/device/gpu_busy_percent", "61");
        put(&dir, "renderD128/gpu_busy_percent", "99"); // not a card device
        assert_eq!(amd_utilization(&dir), Some(61.0));
        put(&dir, "card1/device/gpu_busy_percent", "101"); // out of range ignored
        assert_eq!(amd_utilization(&dir), Some(37.0));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn statvfs_reports_real_capacity_on_the_running_system() {
        let usage = statvfs_usage(Path::new("/")).expect("statvfs /");
        assert!(usage.total > 0);
        assert!(usage.used <= usage.total);
        assert!(usage.percent().unwrap() > 0.0);
    }
    #[test]
    fn nvml_absence_is_graceful_on_machines_without_the_library() {
        // Unit tests may run on machines with or without the NVIDIA driver:
        // opening must never panic and never fake a reading for other GPUs.
        let mut nvml = Nvml::open();
        if let Some(nvml) = nvml.as_mut() {
            assert!(nvml
                .utilization()
                .is_none_or(|value| (0.0..=100.0).contains(&value)));
        }
    }
    #[test]
    fn batteries_read_capacity_charging_ac_full_missing_and_invalid() {
        let dir = fixture();
        assert!(battery(&dir).is_none());
        put(&dir, "BAT0/type", "Battery");
        put(&dir, "BAT0/capacity", "76");
        put(&dir, "BAT0/status", "Charging");
        let b = battery(&dir).unwrap();
        assert_eq!(b.percent, Some(76.0));
        assert_eq!(b.on_ac, Some(true));
        assert_eq!(b.state, BatteryState::Charging);
        put(&dir, "AC/type", "Mains");
        put(&dir, "AC/online", "1");
        put(&dir, "BAT0/status", "Full");
        assert_eq!(battery(&dir).unwrap().state, BatteryState::Full);
        assert_eq!(battery(&dir).unwrap().on_ac, Some(true));
        put(&dir, "AC/online", "0");
        put(&dir, "BAT0/status", "Discharging");
        put(&dir, "BAT0/capacity", "101");
        let b = battery(&dir).unwrap();
        assert_eq!(b.on_ac, Some(false));
        assert!(b.percent.is_none());
        put(&dir, "BAT0/present", "0");
        assert!(battery(&dir).is_none());
        put(&dir, "mouse/type", "Battery");
        put(&dir, "mouse/scope", "Device");
        put(&dir, "mouse/capacity", "99");
        assert!(battery(&dir).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn network_abi_reads_exact_64_bit_counters_and_real_interface_markers() {
        let dir = fixture();
        put(&dir, "eth0/statistics/rx_bytes", "4294967396");
        put(&dir, "eth0/statistics/tx_bytes", "55");
        assert_eq!(counters(&dir, "eth0"), Some((4294967396, 55)));
        assert!(counters(&dir, "absent").is_none());
        put(&dir, "eth0/type", "1");
        assert_eq!(connection(&dir, "eth0"), Connection::Ethernet);
        fs::create_dir_all(dir.join("eth0/wireless")).unwrap();
        assert_eq!(connection(&dir, "eth0"), Connection::Wifi);
        put(&dir, "tun0/tun_flags", "1");
        assert_eq!(connection(&dir, "tun0"), Connection::Tunnel);
        assert_eq!(connection(&dir, "absent"), Connection::Other);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn route_and_region_parsing_do_not_invent_defaults() {
        let routes="Iface Destination Gateway Flags RefCnt Use Metric Mask\neth0 00000000 01010101 0003 0 0 100 00000000\nwlan0 00000000 01010101 0003 0 0 20 00000000\n";
        assert_eq!(default_interface(routes).as_deref(), Some("wlan0"));
        assert!(default_interface("broken").is_none());
        assert_eq!(default_ipv6_interface("00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000064 00000000 00000000 00000003 wlan0").as_deref(),Some("wlan0"));
        assert!(default_ipv6_interface("malformed").is_none());
        assert_eq!(locale_region("es_ES.UTF-8").as_deref(), Some("ES"));
        assert!(locale_region("C.UTF-8").is_none());
    }
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "reads live /proc, sysfs and NVML counters"]
    fn live_linux_metrics() {
        let mut sampler = Sampler::new();
        let _ = sampler.sample();
        std::thread::sleep(std::time::Duration::from_millis(250));
        let sample = sampler.sample();
        println!("{sample:?}");
        assert!(sample
            .cpu_percent
            .is_some_and(|value| (0.0..=100.0).contains(&value)));
        assert!(sample
            .memory
            .is_some_and(|value| value.total > 0 && value.used <= value.total));
        assert!(sample
            .disk
            .is_some_and(|value| value.total > 0 && value.used <= value.total));
        if let Some(gpu) = sample.gpu_percent {
            assert!((0.0..=100.0).contains(&gpu));
        }
    }
}
