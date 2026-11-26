//! Read local configuration only: no probes, subprocesses, DNS or HTTP.
use super::HostInfo;
use core_foundation::{
    base::{CFType, CFTypeRef, TCFType},
    dictionary::CFDictionary,
    string::{CFString, CFStringRef},
};
use std::{
    ffi::{c_void, CStr},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    ptr,
};

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFLocaleCopyCurrent() -> CFTypeRef;
    fn CFLocaleGetValue(locale: CFTypeRef, key: CFStringRef) -> CFTypeRef;
    static kCFLocaleCountryCode: CFStringRef;
}
#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCDynamicStoreCopyValue(store: *const c_void, key: CFStringRef) -> CFTypeRef;
}

pub(super) fn sample() -> HostInfo {
    let primary = primary_interface();
    let mut addresses = interface_addresses();
    // Prefer the OS primary interface, then physical interfaces, IPv4 before IPv6.
    addresses.sort_by_key(|(name, ip)| {
        (
            primary.as_ref() != Some(name),
            !name.starts_with("en"),
            ip.is_ipv6(),
            name.clone(),
            *ip,
        )
    });
    let selected = addresses.into_iter().next();
    HostInfo {
        region: region(),
        local_ip: selected.as_ref().map(|(_, ip)| *ip),
        connection: selected.as_ref().and_then(|(name, _)| connection(name)),
        interface: selected.map(|(name, _)| name),
    }
}
fn region() -> Option<String> {
    // SAFETY: Copy returns an owned locale; GetValue is borrowed while locale lives.
    unsafe {
        let raw = CFLocaleCopyCurrent();
        if raw.is_null() {
            return None;
        }
        let locale = CFType::wrap_under_create_rule(raw);
        let value = CFLocaleGetValue(locale.as_CFTypeRef(), kCFLocaleCountryCode);
        if value.is_null() {
            return None;
        }
        CFType::wrap_under_get_rule(value)
            .downcast::<CFString>()
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
    }
}
fn primary_interface() -> Option<String> {
    for key in ["State:/Network/Global/IPv4", "State:/Network/Global/IPv6"] {
        let key = CFString::new(key);
        // SAFETY: A null store requests a temporary default session. Copy is owned.
        let raw = unsafe { SCDynamicStoreCopyValue(ptr::null(), key.as_concrete_TypeRef()) };
        if raw.is_null() {
            continue;
        }
        let value = unsafe { CFType::wrap_under_create_rule(raw) };
        let Some(dict) = value.downcast::<CFDictionary>() else {
            continue;
        };
        let key = CFString::new("PrimaryInterface");
        if let Some(value) = dict.find(key.as_CFTypeRef()) {
            // SAFETY: The dictionary retains its values through this conversion.
            if let Some(name) =
                unsafe { CFType::wrap_under_get_rule(*value) }.downcast::<CFString>()
            {
                return Some(name.to_string());
            }
        }
    }
    None
}
struct Interfaces(*mut libc::ifaddrs);
impl Drop for Interfaces {
    fn drop(&mut self) {
        // SAFETY: Pointer was successfully allocated by getifaddrs.
        unsafe { libc::freeifaddrs(self.0) };
    }
}
fn interface_addresses() -> Vec<(String, IpAddr)> {
    let mut head = ptr::null_mut();
    // SAFETY: Valid out-pointer; successful linked list remains alive until guard drop.
    if unsafe { libc::getifaddrs(&mut head) } != 0 {
        return Vec::new();
    }
    let _guard = Interfaces(head);
    let mut result = Vec::new();
    let mut next = head;
    while !next.is_null() {
        // SAFETY: Each node/address belongs to the guarded native linked list.
        unsafe {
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
                libc::AF_INET => {
                    let address = &*entry.ifa_addr.cast::<libc::sockaddr_in>();
                    IpAddr::V4(Ipv4Addr::from(u32::from_be(address.sin_addr.s_addr)))
                }
                libc::AF_INET6 => {
                    let address = &*entry.ifa_addr.cast::<libc::sockaddr_in6>();
                    IpAddr::V6(Ipv6Addr::from(address.sin6_addr.s6_addr))
                }
                _ => continue,
            };
            if usable(ip) {
                result.push((
                    CStr::from_ptr(entry.ifa_name)
                        .to_string_lossy()
                        .into_owned(),
                    ip,
                ));
            }
        }
    }
    result
}
fn usable(ip: IpAddr) -> bool {
    !ip.is_loopback()
        && !ip.is_unspecified()
        && !ip.is_multicast()
        && match ip {
            IpAddr::V4(ip) => !ip.is_link_local() && ip != Ipv4Addr::BROADCAST,
            IpAddr::V6(ip) => ip.segments()[0] & 0xffc0 != 0xfe80,
        }
}

fn connection(name: &str) -> Option<super::Connection> {
    use core_foundation::array::{CFArray, CFArrayRef};
    #[link(name = "SystemConfiguration", kind = "framework")]
    extern "C" {
        fn SCNetworkInterfaceCopyAll() -> CFArrayRef;
        fn SCNetworkInterfaceGetBSDName(interface: *const c_void) -> CFStringRef;
        fn SCNetworkInterfaceGetInterfaceType(interface: *const c_void) -> CFStringRef;
    }
    // SAFETY: CopyAll creates an owned array; interface and strings are borrowed
    // from it and converted before the array is released.
    unsafe {
        let raw = SCNetworkInterfaceCopyAll();
        if raw.is_null() {
            return None;
        }
        let interfaces = CFArray::<*const c_void>::wrap_under_create_rule(raw);
        for interface in interfaces.iter() {
            let bsd = SCNetworkInterfaceGetBSDName(*interface);
            if bsd.is_null() || CFString::wrap_under_get_rule(bsd) != name {
                continue;
            }
            let kind = SCNetworkInterfaceGetInterfaceType(*interface);
            if kind.is_null() {
                return None;
            }
            return Some(
                match CFString::wrap_under_get_rule(kind).to_string().as_str() {
                    "IEEE80211" => super::Connection::Wifi,
                    "Ethernet" => super::Connection::Ethernet,
                    "WWAN" => super::Connection::Cellular,
                    "PPP" | "IPSec" | "L2TP" | "PPTP" | "6to4" => super::Connection::Tunnel,
                    _ => super::Connection::Other,
                },
            );
        }
    }
    // utun interfaces are not always represented in SCNetworkInterfaceCopyAll.
    name.starts_with("utun")
        .then_some(super::Connection::Tunnel)
}

pub(super) fn counters(name: &str) -> Option<(u64, u64)> {
    use std::ffi::CString;
    let name = CString::new(name).ok()?;
    // SAFETY: NUL-terminated name and correctly sized native sysctl buffers.
    // NET_RT_IFLIST2 exposes 64-bit counters without privileged IFMIB access.
    unsafe {
        let index = libc::if_nametoindex(name.as_ptr());
        if index == 0 {
            return None;
        }
        let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
        let mut length = 0usize;
        if libc::sysctl(
            mib.as_mut_ptr(),
            6,
            ptr::null_mut(),
            &mut length,
            ptr::null_mut(),
            0,
        ) != 0
            || length == 0
            || length > 1_048_576
        {
            return None;
        }
        let mut bytes = vec![0u8; length];
        if libc::sysctl(
            mib.as_mut_ptr(),
            6,
            bytes.as_mut_ptr().cast(),
            &mut length,
            ptr::null_mut(),
            0,
        ) != 0
            || length > bytes.len()
        {
            return None;
        }
        interface_counters(&bytes[..length], index)
    }
}
fn interface_counters(bytes: &[u8], index: u32) -> Option<(u64, u64)> {
    use std::mem::size_of;
    let mut offset = 0;
    while offset + 4 <= bytes.len() {
        let length = u16::from_ne_bytes([bytes[offset], bytes[offset + 1]]) as usize;
        if length < 4 || length > bytes.len() - offset {
            return None;
        }
        if bytes[offset + 2] == libc::RTM_VERSION as u8
            && bytes[offset + 3] == libc::RTM_IFINFO2 as u8
            && length >= size_of::<libc::if_msghdr2>()
        {
            // SAFETY: Complete ABI-sized integer-only message; byte vectors are not
            // necessarily aligned for native structs, so read_unaligned is required.
            let message = unsafe {
                ptr::read_unaligned(bytes.as_ptr().add(offset).cast::<libc::if_msghdr2>())
            };
            if message.ifm_index as u32 == index {
                return Some((message.ifm_data.ifi_ibytes, message.ifm_data.ifi_obytes));
            }
        }
        offset += length;
    }
    None
}
pub(super) fn battery() -> Option<super::Battery> {
    use core_foundation::{
        array::{CFArray, CFArrayRef},
        dictionary::CFDictionaryRef,
    };
    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
        fn IOPSCopyPowerSourcesList(info: CFTypeRef) -> CFArrayRef;
        fn IOPSGetPowerSourceDescription(info: CFTypeRef, source: CFTypeRef) -> CFDictionaryRef;
    }
    // SAFETY: Both Copy results are owned, descriptions are borrowed from info.
    // Only internal batteries are selected, never Bluetooth devices or UPSs.
    unsafe {
        let raw = IOPSCopyPowerSourcesInfo();
        if raw.is_null() {
            return None;
        }
        let info = CFType::wrap_under_create_rule(raw);
        let raw = IOPSCopyPowerSourcesList(info.as_CFTypeRef());
        if raw.is_null() {
            return None;
        }
        let sources = CFArray::<CFType>::wrap_under_create_rule(raw);
        for source in sources.iter() {
            let raw = IOPSGetPowerSourceDescription(info.as_CFTypeRef(), source.as_CFTypeRef());
            if raw.is_null() {
                continue;
            }
            let dict = CFDictionary::wrap_under_get_rule(raw);
            if let Some(battery) = battery_description(&dict) {
                return Some(battery);
            }
        }
    }
    None
}
fn dictionary_value(dict: &CFDictionary, key: &str) -> Option<CFType> {
    let key = CFString::new(key);
    // SAFETY: Dictionary retains the borrowed value until it is retained here.
    dict.find(key.as_CFTypeRef())
        .map(|v| unsafe { CFType::wrap_under_get_rule(*v) })
}
fn battery_description(dict: &CFDictionary) -> Option<super::Battery> {
    use super::BatteryState;
    use core_foundation::{boolean::CFBoolean, number::CFNumber};
    let string = |key| {
        dictionary_value(dict, key)?
            .downcast::<CFString>()
            .map(|s| s.to_string())
    };
    let boolean = |key| {
        dictionary_value(dict, key)?
            .downcast::<CFBoolean>()
            .map(|b| b.into())
    };
    let number = |key| {
        dictionary_value(dict, key)?
            .downcast::<CFNumber>()?
            .to_f64()
    };
    if string("Type").as_deref() != Some("InternalBattery") || boolean("Is Present") == Some(false)
    {
        return None;
    }
    let percent = number("Current Capacity")
        .zip(number("Max Capacity"))
        .and_then(|(current, max)| {
            (current.is_finite()
                && max.is_finite()
                && max > 0.0
                && current >= 0.0
                && current <= max)
                .then_some((current / max * 100.0) as f32)
        });
    let on_ac = match string("Power Source State").as_deref() {
        Some("AC Power") => Some(true),
        Some("Battery Power") => Some(false),
        _ => None,
    };
    let state = if boolean("Is Charging") == Some(true) {
        BatteryState::Charging
    } else if boolean("Is Charged") == Some(true) {
        BatteryState::Full
    } else if on_ac == Some(false) {
        BatteryState::Discharging
    } else if on_ac == Some(true) {
        BatteryState::NotCharging
    } else {
        BatteryState::Unknown
    };
    Some(super::Battery {
        percent,
        on_ac,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routing_messages_require_complete_header_and_keep_64_bit_counters() {
        use std::mem::{offset_of, size_of};
        let mut bytes = vec![0; size_of::<libc::if_msghdr2>()];
        let len = bytes.len();
        bytes[0..2].copy_from_slice(&(len as u16).to_ne_bytes());
        bytes[2] = libc::RTM_VERSION as u8;
        bytes[3] = libc::RTM_IFINFO2 as u8;
        let index = offset_of!(libc::if_msghdr2, ifm_index);
        bytes[index..index + 2].copy_from_slice(&3u16.to_ne_bytes());
        let data = offset_of!(libc::if_msghdr2, ifm_data);
        let rx = data + offset_of!(libc::if_data64, ifi_ibytes);
        let tx = data + offset_of!(libc::if_data64, ifi_obytes);
        bytes[rx..rx + 8].copy_from_slice(&5_000_000_000u64.to_ne_bytes());
        bytes[tx..tx + 8].copy_from_slice(&90u64.to_ne_bytes());
        assert_eq!(interface_counters(&bytes, 3), Some((5_000_000_000, 90)));
        assert!(interface_counters(&bytes, 4).is_none());
        assert!(interface_counters(&bytes[..len - 1], 3).is_none());
        assert!(interface_counters(&[0; 4], 3).is_none());
    }
    #[test]
    fn battery_dictionary_requires_internal_device_and_valid_capacity() {
        use core_foundation::{boolean::CFBoolean, number::CFNumber};
        let make = |kind: &str, current: i32, max: i32, charging: bool| {
            CFDictionary::from_CFType_pairs(&[
                (
                    CFString::new("Type").as_CFType(),
                    CFString::new(kind).as_CFType(),
                ),
                (
                    CFString::new("Current Capacity").as_CFType(),
                    CFNumber::from(current).as_CFType(),
                ),
                (
                    CFString::new("Max Capacity").as_CFType(),
                    CFNumber::from(max).as_CFType(),
                ),
                (
                    CFString::new("Is Charging").as_CFType(),
                    CFBoolean::from(charging).as_CFType(),
                ),
                (
                    CFString::new("Power Source State").as_CFType(),
                    CFString::new("AC Power").as_CFType(),
                ),
            ])
            .to_untyped()
        };
        assert!(battery_description(&make("UPS", 50, 100, false)).is_none());
        let b = battery_description(&make("InternalBattery", 76, 100, true)).unwrap();
        assert_eq!(b.percent, Some(76.0));
        assert_eq!(b.on_ac, Some(true));
        assert_eq!(b.state, super::super::BatteryState::Charging);
        assert!(
            battery_description(&make("InternalBattery", 101, 100, false))
                .unwrap()
                .percent
                .is_none()
        );
        assert!(battery_description(&make("InternalBattery", 0, 0, false))
            .unwrap()
            .percent
            .is_none());
    }
    #[test]
    fn local_candidates_keep_private_addresses_but_exclude_unusable_ones() {
        for ip in [
            "127.0.0.1",
            "0.0.0.0",
            "169.254.1.2",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(!usable(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "192.168.1.2",
            "10.0.0.1",
            "172.16.0.1",
            "fd00::1",
            "2001:db8::1",
        ] {
            assert!(usable(ip.parse().unwrap()), "{ip}");
        }
    }
    #[test]
    #[ignore = "Reads native host configuration; run explicitly on macOS"]
    fn live_host_configuration() {
        let info = sample();
        eprintln!("{info:?}; battery: {:?}", battery());
        if let Some(name) = info.interface.as_deref() {
            eprintln!("64-bit interface counters: {:?}", counters(name));
        }
        if let Some(ip) = info.local_ip {
            assert!(usable(ip));
            assert!(info.interface.is_some());
        }
        if let Some(region) = info.region {
            assert!(!region.is_empty());
        }
    }
}
