#![forbid(unsafe_code)]
//! SigmaOS-drivers-detector — PCI/USB device + driver binding audit.
//!
//! Reads /sys/bus/pci/devices and /sys/bus/usb/devices: vendor:device
//! IDs, bound driver (driver symlink), and modalias for modprobe.
//! Reports devices with no bound driver.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Device {
    pub bus: String, // "pci" or "usb"
    pub id: String,  // sysfs dir name e.g. "0000:00:1f.2"
    pub vendor: String,
    pub device: String,
    pub driver: Option<String>,
    pub modalias: Option<String>,
    pub path: PathBuf,
}

fn read_sys(path: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(path.join(name))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Bound driver name via the `driver` symlink target.
fn bound_driver(dev_path: &Path) -> Option<String> {
    let link = dev_path.join("driver");
    std::fs::canonicalize(&link)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
}

/// Scan a sysfs bus devices dir.
pub fn scan_bus(bus: &str, dir: &Path) -> Vec<Device> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let id = e.file_name().to_string_lossy().into_owned();
        // skip interface children like "1-2:1.0" (usb) and port dirs
        if bus == "usb" && id.contains(':') {
            continue;
        }
        out.push(Device {
            bus: bus.to_string(),
            id: id.clone(),
            vendor: read_sys(&p, "vendor").unwrap_or_default(),
            device: read_sys(&p, "device").unwrap_or_default(),
            driver: bound_driver(&p),
            modalias: read_sys(&p, "modalias"),
            path: p,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// All devices under /sys/bus.
pub fn scan_all(sysfs: &Path) -> Vec<Device> {
    let mut out = scan_bus("pci", &sysfs.join("bus/pci/devices"));
    out.extend(scan_bus("usb", &sysfs.join("bus/usb/devices")));
    out
}

/// Devices with no bound driver (potential missing driver).
pub fn unbound(devs: &[Device]) -> Vec<&Device> {
    devs.iter().filter(|d| d.driver.is_none()).collect()
}

/// Driver → device count histogram.
pub fn driver_histogram(devs: &[Device]) -> std::collections::BTreeMap<String, usize> {
    let mut m = std::collections::BTreeMap::new();
    for d in devs {
        if let Some(dr) = &d.driver {
            *m.entry(dr.clone()).or_insert(0) += 1;
        }
    }
    m
}

/// PCI vendor name table (common IDs → name).
pub fn pci_vendor_name(vendor: &str) -> Option<&'static str> {
    Some(match vendor {
        "0x8086" => "Intel",
        "0x10de" => "NVIDIA",
        "0x1002" => "AMD/ATI",
        "0x1b21" => "ASMedia",
        "0x1d6b" => "Linux Foundation (virtio)",
        "0x1af4" => "Red Hat (virtio)",
        "0x1234" => "Bochs/QEMU",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_bus_parses_sysfs() {
        let root = std::env::temp_dir().join(format!("sigmaos-dd-{}", std::process::id()));
        let dev = root.join("0000:00:1f.2");
        std::fs::create_dir_all(&dev).unwrap();
        std::fs::write(dev.join("vendor"), "0x8086").unwrap();
        std::fs::write(dev.join("device"), "0x9d03").unwrap();
        std::fs::write(dev.join("modalias"), "pci:v00008086d00009D03").unwrap();
        let devs = scan_bus("pci", &root);
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].vendor, "0x8086");
        assert!(devs[0].driver.is_none()); // no driver symlink
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn usb_interface_children_skipped() {
        let root = std::env::temp_dir().join(format!("sigmaos-dd-usb-{}", std::process::id()));
        std::fs::create_dir_all(root.join("1-2")).unwrap();
        std::fs::create_dir_all(root.join("1-2:1.0")).unwrap();
        let devs = scan_bus("usb", &root);
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].id, "1-2");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn driver_histogram_counts() {
        let d = vec![
            Device {
                bus: "pci".into(),
                id: "a".into(),
                vendor: String::new(),
                device: String::new(),
                driver: Some("e1000".into()),
                modalias: None,
                path: PathBuf::new(),
            },
            Device {
                bus: "pci".into(),
                id: "b".into(),
                vendor: String::new(),
                device: String::new(),
                driver: Some("e1000".into()),
                modalias: None,
                path: PathBuf::new(),
            },
            Device {
                bus: "pci".into(),
                id: "c".into(),
                vendor: String::new(),
                device: String::new(),
                driver: None,
                modalias: None,
                path: PathBuf::new(),
            },
        ];
        let h = driver_histogram(&d);
        assert_eq!(h.get("e1000"), Some(&2));
        assert_eq!(unbound(&d).len(), 1);
    }
}
