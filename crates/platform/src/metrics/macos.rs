use super::{cpu_percent, SystemSample, Usage};
use core_foundation::{
    base::{CFType, CFTypeRef, TCFType},
    dictionary::{CFDictionary, CFDictionaryRef, CFMutableDictionaryRef},
    number::CFNumber,
    string::{CFString, CFStringRef},
};
use std::{
    ffi::{c_char, c_void},
    mem::{size_of, MaybeUninit},
    ptr,
};

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
    fn IOServiceGetMatchingServices(
        port: u32,
        matching: CFDictionaryRef,
        iterator: *mut u32,
    ) -> i32;
    fn IOIteratorNext(iterator: u32) -> u32;
    fn IOObjectRelease(object: u32) -> i32;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: CFStringRef,
        allocator: *const c_void,
        options: u32,
    ) -> CFTypeRef;
}
// Apple Mach's task-self accessor is a C macro reading this process-local port.
extern "C" {
    fn mach_host_self() -> u32;
    static mach_task_self_: u32;
    fn mach_port_deallocate(task: u32, name: u32) -> i32;
}
struct IoObject(u32);
impl Drop for IoObject {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                IOObjectRelease(self.0);
            }
        }
    }
}

pub(super) struct Sampler {
    host: u32,
    network: super::HostInfo,
    network_sampled: std::time::Instant,
    traffic: super::NetworkTracker,
    battery: Option<super::Battery>,
    previous: Option<[u32; 4]>,
    memory_total: Option<u64>,
    page_size: u64,
}
impl Sampler {
    pub fn new() -> Self {
        // SAFETY: These APIs return an owned send right and read-only system values.
        let host = unsafe { mach_host_self() };
        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(0) as u64;
        let mut total = 0u64;
        let mut length = size_of::<u64>();
        let status = unsafe {
            libc::sysctlbyname(
                c"hw.memsize".as_ptr(),
                (&mut total as *mut u64).cast(),
                &mut length,
                ptr::null_mut(),
                0,
            )
        };
        Self {
            host,
            network: super::host::sample(),
            network_sampled: std::time::Instant::now(),
            traffic: super::NetworkTracker::default(),
            battery: super::host::battery(),
            previous: None,
            memory_total: (status == 0 && length == size_of::<u64>() && total > 0).then_some(total),
            page_size,
        }
    }
    pub fn sample(&mut self) -> SystemSample {
        if self.network_sampled.elapsed() >= std::time::Duration::from_secs(5) {
            self.network = super::host::sample();
            self.battery = super::host::battery();
            self.network_sampled = std::time::Instant::now();
        }
        let current = self.cpu_ticks();
        let cpu = current
            .zip(self.previous)
            .and_then(|(now, old)| cpu_percent(old, now));
        self.previous = current;
        let network = self.traffic.update(
            self.network.interface.as_deref(),
            self.network
                .interface
                .as_deref()
                .and_then(super::host::counters),
            std::time::Instant::now(),
        );
        SystemSample {
            network,
            battery: self.battery,
            host: self.network.clone(),
            cpu_percent: cpu,
            gpu_percent: gpu_usage(),
            memory: self.memory_usage(),
            disk: disk_usage(),
            sampled_at: std::time::Instant::now(),
        }
    }
    fn cpu_ticks(&self) -> Option<[u32; 4]> {
        let mut info = MaybeUninit::<libc::host_cpu_load_info>::zeroed();
        let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
        // SAFETY: ABI-correct buffer/count; read it only on a complete successful reply.
        let status = unsafe {
            libc::host_statistics(
                self.host,
                libc::HOST_CPU_LOAD_INFO,
                info.as_mut_ptr().cast(),
                &mut count,
            )
        };
        (status == libc::KERN_SUCCESS && count == libc::HOST_CPU_LOAD_INFO_COUNT)
            .then(|| unsafe { info.assume_init().cpu_ticks })
    }
    fn memory_usage(&self) -> Option<Usage> {
        let total = self.memory_total?;
        if self.page_size == 0 {
            return None;
        }
        let mut info = MaybeUninit::<libc::vm_statistics64>::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        // SAFETY: libc supplies the buffer ABI; check success and the consumed prefix below.
        let status = unsafe {
            libc::host_statistics64(
                self.host,
                libc::HOST_VM_INFO64,
                info.as_mut_ptr().cast(),
                &mut count,
            )
        };
        // New libc headers include VM fields that older kernels do not return.
        // Only require the initialized prefix through the last field we use.
        if status != libc::KERN_SUCCESS || !vm_prefix_complete(count) {
            return None;
        }
        let info = unsafe { info.assume_init() };
        let pages = u64::from(info.internal_page_count)
            .saturating_sub(u64::from(info.purgeable_count))
            .saturating_add(u64::from(info.wire_count))
            .saturating_add(u64::from(info.compressor_page_count));
        Some(Usage {
            used: pages.saturating_mul(self.page_size).min(total),
            total,
        })
    }
}
impl Drop for Sampler {
    fn drop(&mut self) {
        // SAFETY: Release only the send right acquired by mach_host_self.
        if self.host != 0 {
            unsafe {
                mach_port_deallocate(mach_task_self_, self.host);
            }
        }
    }
}
fn vm_prefix_complete(count: u32) -> bool {
    let required = std::mem::offset_of!(libc::vm_statistics64, internal_page_count)
        + size_of::<libc::natural_t>();
    count as usize * size_of::<libc::integer_t>() >= required
}
fn disk_usage() -> Option<Usage> {
    let mut info = MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: Constant NUL-terminated system-volume path and ABI-correct output.
    if unsafe { libc::statfs(c"/".as_ptr(), info.as_mut_ptr()) } != 0 {
        return None;
    }
    let info = unsafe { info.assume_init() };
    let total = info.f_blocks.saturating_mul(u64::from(info.f_bsize));
    let available = info.f_bavail.saturating_mul(u64::from(info.f_bsize));
    (total > 0).then_some(Usage {
        used: total.saturating_sub(available),
        total,
    })
}
fn device_utilization(properties: &CFType) -> Option<f32> {
    let dictionary = properties.downcast::<CFDictionary>()?;
    let key = CFString::new("Device Utilization %");
    let value = dictionary.find(key.as_CFTypeRef())?;
    // SAFETY: IORegistry properties are retained CF objects, not raw scalar data.
    let value = unsafe { CFType::wrap_under_get_rule(*value) };
    let value = value.downcast::<CFNumber>()?.to_f64()?;
    (value.is_finite() && (0.0..=100.0).contains(&value)).then_some(value as f32)
}
fn gpu_usage() -> Option<f32> {
    // IOServiceGetMatchingServices consumes the matching dictionary, even on error.
    let matching = unsafe { IOServiceMatching(c"IOAccelerator".as_ptr()) };
    if matching.is_null() {
        return None;
    }
    let mut iterator = 0;
    let status = unsafe { IOServiceGetMatchingServices(0, matching, &mut iterator) };
    let iterator = IoObject(iterator);
    if status != libc::KERN_SUCCESS {
        return None;
    }
    let key = CFString::new("PerformanceStatistics");
    let mut busiest: Option<f32> = None;
    loop {
        let device = IoObject(unsafe { IOIteratorNext(iterator.0) });
        if device.0 == 0 {
            break;
        }
        let properties = unsafe {
            IORegistryEntryCreateCFProperty(device.0, key.as_concrete_TypeRef(), ptr::null(), 0)
        };
        if properties.is_null() {
            continue;
        }
        // SAFETY: CreateCFProperty returns an owned CF object; dynamic type is checked.
        let properties = unsafe { CFType::wrap_under_create_rule(properties) };
        if let Some(value) = device_utilization(&properties) {
            busiest = Some(busiest.map_or(value, |previous| previous.max(value)));
        }
    }
    busiest
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpu_statistics_validate_types_ranges_and_missing_driver_values() {
        let key = CFString::new("Device Utilization %");
        for (value, expected) in [
            (0.0, Some(0.0)),
            (42.0, Some(42.0)),
            (101.0, None),
            (-1.0, None),
        ] {
            let dict = CFDictionary::from_CFType_pairs(&[(
                key.clone(),
                CFNumber::from(value).as_CFType(),
            )]);
            assert_eq!(device_utilization(&dict.as_CFType()), expected);
        }
        assert_eq!(
            device_utilization(&CFString::new("unsupported").as_CFType()),
            None
        );
        let dict =
            CFDictionary::from_CFType_pairs(&[(key, CFString::new("not a counter").as_CFType())]);
        assert_eq!(device_utilization(&dict.as_CFType()), None);
    }
    #[test]
    fn vm_stats_accept_supported_prefix_without_requiring_new_kernel_extensions() {
        assert!(vm_prefix_complete(40));
        assert!(vm_prefix_complete(libc::HOST_VM_INFO64_COUNT));
        assert!(!vm_prefix_complete(1));
    }
    #[test]
    #[ignore = "reads live macOS CPU/VM/filesystem/IOKit counters"]
    fn live_macos_metrics() {
        let mut sampler = Sampler::new();
        let _ = sampler.sample();
        std::thread::sleep(std::time::Duration::from_millis(250));
        let sample = sampler.sample();
        println!("{sample:?}");
        assert!(sample
            .cpu_percent
            .is_some_and(|v| (0.0..=100.0).contains(&v)));
        assert!(sample
            .memory
            .is_some_and(|v| v.total > 0 && v.used <= v.total));
        assert!(sample
            .disk
            .is_some_and(|v| v.total > 0 && v.used <= v.total));
        if let Some(gpu) = sample.gpu_percent {
            assert!((0.0..=100.0).contains(&gpu));
        }
    }
}
