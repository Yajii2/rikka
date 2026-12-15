use serde::{Deserialize, Serialize};

use crate::cpu::CpuLevel;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    GeProton,
    DwProton,
    ProtonCachyos,
    ProtonEm,
    UmuProton,
}

impl Source {
    pub const ALL: [Source; 5] = [
        Source::GeProton,
        Source::DwProton,
        Source::ProtonCachyos,
        Source::ProtonEm,
        Source::UmuProton,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Source::GeProton => "GE-Proton",
            Source::DwProton => "DW-Proton",
            Source::ProtonCachyos => "Proton-CachyOS",
            Source::ProtonEm => "Proton-EM",
            Source::UmuProton => "UMU-Proton",
        }
    }

    #[must_use]
    pub fn repository(self) -> &'static str {
        match self {
            Source::GeProton => "GloriousEggroll/proton-ge-custom",
            Source::DwProton => "dawn-winery/dwproton-mirror",
            Source::ProtonCachyos => "CachyOS/proton-cachyos",
            Source::ProtonEm => "BananaWorks07/Proton",
            Source::UmuProton => "Open-Wine-Components/umu-proton",
        }
    }

    #[must_use]
    pub fn from_folder(folder: &str) -> Option<Source> {
        let lower = folder.to_ascii_lowercase();
        Source::ALL.into_iter().find(|source| match source {
            Source::GeProton => lower.starts_with("ge-proton"),
            Source::DwProton => lower.starts_with("dwproton"),
            Source::ProtonCachyos => lower.starts_with("proton-cachyos"),
            Source::ProtonEm => lower.starts_with("proton-em"),
            Source::UmuProton => lower.starts_with("umu-proton"),
        })
    }

    pub(crate) fn asset_rank(self, name: &str, level: CpuLevel) -> Option<u8> {
        let lower = name.to_ascii_lowercase();
        if lower.contains("aarch64") || lower.contains("arm64") {
            return None;
        }
        match self {
            Source::GeProton | Source::UmuProton => lower.ends_with(".tar.gz").then_some(0),
            Source::DwProton => {
                (lower.ends_with(".tar.xz") && lower.contains("x86_64")).then_some(0)
            }
            Source::ProtonEm => lower.ends_with(".tar.xz").then_some(0),
            Source::ProtonCachyos => {
                let stem = lower.strip_suffix(".tar.xz")?;
                if stem.ends_with("-llvm") || !stem.contains("-slr-") {
                    return None;
                }
                match stem.rsplit('-').next()? {
                    "x86_64_v3" if level >= CpuLevel::V3 => Some(1),
                    "x86_64" => Some(0),
                    _ => None,
                }
            }
        }
    }
}
