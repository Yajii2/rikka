use std::path::{Path, PathBuf};

use rikka_shipped::Shipped;

const NTSYNC_DEVICE: &str = "/dev/ntsync";
const NTSYNC_KERNEL: (u32, u32) = (6, 14);
const DRM: &str = "/sys/class/drm";
const FULL_NICE_RANGE: u64 = 40;
const HOST_ENVIRONMENT: Shipped = Shipped {
    variable: "RIKKA_WINE_PATH",
    installed: "lib/rikka-wine",
};
const HOST_PROGRAM: &str = "host";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ntsync {
    Available,
    NotLoaded,
    KernelTooOld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priorities {
    Full,
    Limited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GpuVendor {
    Amd,
    Intel,
    Nvidia,
    Other(u16),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub kernel: String,
    pub ntsync: Ntsync,
    pub priorities: Priorities,
    pub gpus: Vec<GpuVendor>,
    pub wayland: bool,
    pub environment: Option<PathBuf>,
}

impl Host {
    #[must_use]
    pub fn probe() -> Host {
        let kernel = rustix::system::uname()
            .release()
            .to_string_lossy()
            .into_owned();
        let ntsync = match std::fs::File::open(NTSYNC_DEVICE) {
            Ok(_) => Ntsync::Available,
            Err(_) if kernel_at_least(&kernel, NTSYNC_KERNEL) => Ntsync::NotLoaded,
            Err(_) => Ntsync::KernelTooOld,
        };
        let priorities = match rustix::process::getrlimit(rustix::process::Resource::Nice).current {
            Some(limit) if limit >= FULL_NICE_RANGE => Priorities::Full,
            None => Priorities::Full,
            Some(_) => Priorities::Limited,
        };
        Host {
            ntsync,
            priorities,
            gpus: gpu_vendors(Path::new(DRM)),
            wayland: std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty()),
            environment: HOST_ENVIRONMENT.find(HOST_PROGRAM),
            kernel,
        }
    }

    #[must_use]
    pub fn has_gpu(&self, vendor: GpuVendor) -> bool {
        self.gpus.contains(&vendor)
    }
}

fn kernel_at_least(release: &str, wanted: (u32, u32)) -> bool {
    let mut numbers = release
        .split(|ch: char| !ch.is_ascii_digit())
        .filter_map(|part| part.parse::<u32>().ok());
    let major = numbers.next().unwrap_or(0);
    let minor = numbers.next().unwrap_or(0);
    (major, minor) >= wanted
}

fn gpu_vendors(drm: &Path) -> Vec<GpuVendor> {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return Vec::new();
    };
    let mut vendors = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path().join("device/vendor")) else {
            continue;
        };
        let Ok(code) = u16::from_str_radix(text.trim().trim_start_matches("0x"), 16) else {
            continue;
        };
        let vendor = match code {
            0x1002 => GpuVendor::Amd,
            0x8086 => GpuVendor::Intel,
            0x10de => GpuVendor::Nvidia,
            other => GpuVendor::Other(other),
        };
        if !vendors.contains(&vendor) {
            vendors.push(vendor);
        }
    }
    vendors
}
