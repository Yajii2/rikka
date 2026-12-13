use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use crate::error::{Error, Result};

const DEFAULT_SEAT: &str = "seat0";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Gpu {
    path: PathBuf,
    name: String,
    number: u64,
    boots: bool,
    renders: bool,
}

impl Gpu {
    pub fn all(seat: &str, patience: Duration) -> Result<Vec<Self>> {
        let monitor = udev::MonitorBuilder::new()
            .and_then(|builder| builder.match_subsystem("drm"))
            .and_then(|builder| builder.listen())
            .map_err(Error::Udev)?;
        let mut gpus = Self::scan(seat)?;
        if !any_renders(&gpus) {
            tracing::info!(
                "waiting up to {} s for a GPU that renders on {seat}",
                patience.as_secs()
            );
            let deadline = Instant::now() + patience;
            while !any_renders(&gpus) && readable(&monitor, deadline)? {
                monitor.iter().for_each(drop);
                gpus = Self::scan(seat)?;
            }
        }
        if gpus.is_empty() {
            return Err(Error::NoGpu(seat.to_owned()));
        }
        Ok(gpus)
    }

    fn scan(seat: &str) -> Result<Vec<Self>> {
        let mut enumerator = udev::Enumerator::new().map_err(Error::Udev)?;
        enumerator.match_subsystem("drm").map_err(Error::Udev)?;
        enumerator
            .match_sysname("card[0-9]*")
            .map_err(Error::Udev)?;
        let mut gpus: Vec<Self> = enumerator
            .scan_devices()
            .map_err(Error::Udev)?
            .filter(|device| is_card(device) && on_seat(device, seat))
            .filter_map(|device| Self::from_udev(&device))
            .collect();
        gpus.sort_by_key(|gpu| (!gpu.boots, gpu.number));
        Ok(gpus)
    }

    pub(crate) fn from_udev(device: &udev::Device) -> Option<Self> {
        let path = device.devnode()?.to_owned();
        let number = device.devnum()?;
        let boots = device
            .parent_with_subsystem("pci")
            .ok()
            .flatten()
            .and_then(|pci| pci.attribute_value("boot_vga").map(|value| value == "1"))
            .unwrap_or(false);
        Some(Self {
            path,
            name: device.sysname().to_string_lossy().into_owned(),
            number,
            boots,
            renders: has_render_node(device),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn device_number(&self) -> u64 {
        self.number
    }

    pub fn major(&self) -> u32 {
        rustix::fs::major(self.number)
    }

    pub fn minor(&self) -> u32 {
        rustix::fs::minor(self.number)
    }
}

fn any_renders(gpus: &[Gpu]) -> bool {
    gpus.iter().any(|gpu| gpu.renders)
}

fn has_render_node(card: &udev::Device) -> bool {
    let Ok(minors) = fs::read_dir(card.syspath().join("device/drm")) else {
        return false;
    };
    minors
        .flatten()
        .any(|minor| minor.file_name().to_string_lossy().starts_with("renderD"))
}

fn readable(monitor: &udev::MonitorSocket, deadline: Instant) -> Result<bool> {
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(false);
        }
        let timeout = Timespec::try_from(remaining).expect("a GPU patience fits a timespec");
        let mut polled = [PollFd::new(monitor, PollFlags::IN)];
        match poll(&mut polled, Some(&timeout)) {
            Ok(0) => return Ok(false),
            Ok(_) => return Ok(true),
            Err(Errno::INTR) => continue,
            Err(error) => return Err(Error::Udev(error.into())),
        }
    }
}

pub(crate) fn on_seat(device: &udev::Device, seat: &str) -> bool {
    device
        .property_value("ID_SEAT")
        .unwrap_or(OsStr::new(DEFAULT_SEAT))
        == seat
}

pub(crate) fn is_card(device: &udev::Device) -> bool {
    device.sysname().to_string_lossy().starts_with("card")
        && !device.sysname().to_string_lossy().contains('-')
}
