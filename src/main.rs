#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-drivers — device/driver binding inventory CLI.
//!
//! Usage:
//!   sigmaos-drivers list [pci|usb]
//!   sigmaos-drivers unbound           # devices with no driver
//!   sigmaos-drivers drivers           # driver→count histogram
//!
//! Env SIGMAOS_SYSFS overrides /sys.

use drivers_detector as lib;
use std::path::PathBuf;
use std::process::ExitCode;

fn sysfs() -> PathBuf {
    PathBuf::from(std::env::var("SIGMAOS_SYSFS").unwrap_or_else(|_| "/sys".into()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: sigmaos-drivers <list|unbound|drivers> [bus]");
        return ExitCode::from(2);
    }
    let s = sysfs();
    let bus = args.get(2).map(String::as_str);
    let devs = match bus {
        Some("pci") => lib::scan_bus("pci", &s.join("bus/pci/devices")),
        Some("usb") => lib::scan_bus("usb", &s.join("bus/usb/devices")),
        _ => lib::scan_all(&s),
    };
    match args[1].as_str() {
        "list" => {
            for d in &devs {
                let drv = d.driver.as_deref().unwrap_or("-");
                let vend = lib::pci_vendor_name(&d.vendor).unwrap_or("");
                println!(
                    "{:<5} {:<16} {:<10} {:<10} {:<20} {}",
                    d.bus, d.id, d.vendor, d.device, drv, vend
                );
            }
            println!("{} device(s)", devs.len());
            ExitCode::SUCCESS
        }
        "unbound" => {
            let u = lib::unbound(&devs);
            for d in &u {
                println!(
                    "{} {} vendor={} device={} modalias={}",
                    d.bus,
                    d.id,
                    d.vendor,
                    d.device,
                    d.modalias.as_deref().unwrap_or("-")
                );
            }
            println!("{} unbound device(s)", u.len());
            if u.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "drivers" => {
            for (drv, n) in lib::driver_histogram(&devs) {
                println!("{n:>4} {drv}");
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: sigmaos-drivers <list|unbound|drivers> [bus]");
            ExitCode::from(2)
        }
    }
}
