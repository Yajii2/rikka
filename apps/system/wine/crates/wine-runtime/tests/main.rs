use wine_runtime::{RuntimeId, digest_for, version_in};

const SUMS: &str = "\
e635a531f39623a150e8a78f08b07b01b9adfdb932aa06fa04354329ce8be198 *BUILD_ID.txt
2382203671c227d563dbae48d3bc5efc7bdc9c2ccc3a062ca9ee90a335d0de64 *SteamLinuxRuntime_4-arm64.tar.xz
137C4BBB3527DE425518E404B9B188C88F07886FECC29504134F29E7F28EE0EF *SteamLinuxRuntime_4.tar.xz
";

#[test]
fn finds_the_archive_digest_exactly() {
    assert_eq!(
        digest_for(SUMS, "SteamLinuxRuntime_4.tar.xz").as_deref(),
        Some("137c4bbb3527de425518e404b9b188c88f07886fecc29504134f29e7f28ee0ef")
    );
    assert_eq!(digest_for(SUMS, "SteamLinuxRuntime_4"), None);
    assert_eq!(
        digest_for(
            "short *SteamLinuxRuntime_4.tar.xz",
            "SteamLinuxRuntime_4.tar.xz"
        ),
        None
    );
}

#[test]
fn maps_tool_app_ids_to_runtimes() {
    assert_eq!(RuntimeId::from_app_id("1628350"), Some(RuntimeId::Sniper));
    assert_eq!(RuntimeId::from_app_id("4183110"), Some(RuntimeId::SteamRt4));
    assert_eq!(RuntimeId::from_app_id("1391110"), None);
}

#[test]
fn reads_the_platform_version_from_versions_txt() {
    let versions = "#Name\tVersion\t(Project)\nsteamrt4\t4.0.20261021.265997\t(steamrt4 platform)\npressure-vessel\t0.20261014.0\n";
    assert_eq!(
        version_in(versions, "steamrt4").as_deref(),
        Some("4.0.20261021.265997")
    );
    assert_eq!(version_in(versions, "sniper"), None);
}
