//! Local Linux ABI readers. No command execution, daemon, HTTP or privileges.
use super::{Battery, BatteryState, Connection};
use std::{fs, path::Path};

#[cfg(any(target_os = "linux", test))]
pub(super) struct Sampler {
    traffic: super::NetworkTracker,
}
#[cfg(any(target_os = "linux", test))]
impl Sampler {
    pub fn new() -> Self {
        Self {
            traffic: super::NetworkTracker::default(),
        }
    }
    pub fn sample(&mut self) -> super::SystemSample {
        let host = host();
        let counters = host
            .interface
            .as_deref()
            .and_then(|name| counters(Path::new("/sys/class/net"), name));
        let network = self.traffic.update(
            host.interface.as_deref(),
            counters,
            std::time::Instant::now(),
        );
        super::SystemSample {
            host,
            network,
            battery: battery(Path::new("/sys/class/power_supply")),
            ..Default::default()
        }
    }
}
fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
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
        ffi::CStr,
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
}
