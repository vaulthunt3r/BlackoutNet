#[test]
fn report_finishes_and_contains_sharing_and_power_diagnostics() {
    let report=blackoutnet::diagnostics::collect().expect("Read-only Windows diagnostics should finish within the bounded deadline");
    for section in ["=== Network addresses and profiles ===","=== SMB listener and existing shares ===","=== SMB firewall rules","=== Wi-Fi power saving on AC and battery ===","=== Recent suspend"] {
        assert!(report.contains(section),"Missing report section: {section}");
    }
    std::fs::create_dir_all("checks/windows-diagnostics").unwrap();
    std::fs::write("checks/windows-diagnostics/report.txt",report).unwrap();
}
