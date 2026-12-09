use std::path::PathBuf;
use std::process::Command;

struct CheckResult {
    name: &'static str,
    passed: bool,
    detail: String,
    fix_hint: Option<&'static str>,
}

impl CheckResult {
    fn pass(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            passed: true,
            detail: detail.into(),
            fix_hint: None,
        }
    }

    fn fail(name: &'static str, detail: impl Into<String>, fix_hint: &'static str) -> Self {
        Self {
            name,
            passed: false,
            detail: detail.into(),
            fix_hint: Some(fix_hint),
        }
    }
}

/// Run environment diagnostics and print pass/fail lines with actionable fix hints.
pub fn run_doctor() -> anyhow::Result<()> {
    println!("RustSight Doctor (v{})", env!("CARGO_PKG_VERSION"));
    println!();

    let results = vec![
        check_windows_version(),
        check_dpi_awareness(),
        check_elevation(),
        check_wgc(),
        check_cargo_on_path(),
        check_msvc_toolchain(),
    ];

    let mut failures = 0usize;
    for r in &results {
        let tag = if r.passed { "PASS" } else { "FAIL" };
        println!("[{tag}] {}: {}", r.name, r.detail);
        if !r.passed {
            failures += 1;
            if let Some(hint) = r.fix_hint {
                println!("       Fix: {hint}");
            }
        }
    }

    println!();
    if failures == 0 {
        println!("All {} checks passed.", results.len());
        Ok(())
    } else {
        anyhow::bail!("{failures} of {} check(s) failed.", results.len());
    }
}

#[cfg(windows)]
fn check_windows_version() -> CheckResult {
    #[repr(C)]
    struct OsVersionInfoW {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(lp_version_information: *mut OsVersionInfoW) -> i32;
    }

    let mut info = OsVersionInfoW {
        dw_os_version_info_size: std::mem::size_of::<OsVersionInfoW>() as u32,
        dw_major_version: 0,
        dw_minor_version: 0,
        dw_build_number: 0,
        dw_platform_id: 0,
        sz_csd_version: [0; 128],
    };

    let status = unsafe { RtlGetVersion(&mut info) };
    if status != 0 {
        return CheckResult::fail(
            "Windows version",
            format!("RtlGetVersion failed with NTSTATUS 0x{status:08x}"),
            "Ensure you are running on Windows 10 (build 18362+) or Windows 11.",
        );
    }

    let major = info.dw_major_version;
    let minor = info.dw_minor_version;
    let build = info.dw_build_number;
    let label = if major >= 10 && build >= 22000 {
        "Windows 11"
    } else if major >= 10 {
        "Windows 10"
    } else {
        "Windows"
    };
    let detail = format!("{label} ({major}.{minor}.{build})");

    if major > 10 || (major == 10 && build >= 18362) {
        CheckResult::pass("Windows version", detail)
    } else {
        CheckResult::fail(
            "Windows version",
            detail,
            "Upgrade to Windows 10 version 1903 (build 18362) or Windows 11 for Windows Graphics Capture support.",
        )
    }
}

#[cfg(not(windows))]
fn check_windows_version() -> CheckResult {
    CheckResult::fail(
        "Windows version",
        format!("Non-Windows OS ({})", std::env::consts::OS),
        "RustSight currently supports Windows 10 (build 18362+) and Windows 11 only.",
    )
}

#[cfg(windows)]
fn check_dpi_awareness() -> CheckResult {
    use windows::Win32::UI::HiDpi::{
        AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        GetThreadDpiAwarenessContext, SetProcessDpiAwarenessContext,
    };

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let current = GetThreadDpiAwarenessContext();
        if AreDpiAwarenessContextsEqual(current, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
            .as_bool()
        {
            CheckResult::pass("DPI awareness", "Per-Monitor Aware V2")
        } else {
            CheckResult::fail(
                "DPI awareness",
                "Process is not Per-Monitor Aware V2",
                "Clear any DPI compatibility override on rustsight.exe (Properties -> Compatibility -> Change high DPI settings).",
            )
        }
    }
}

#[cfg(not(windows))]
fn check_dpi_awareness() -> CheckResult {
    CheckResult::fail(
        "DPI awareness",
        "Windows HiDPI APIs unavailable on this OS",
        "Run rustsight on Windows.",
    )
}

#[cfg(windows)]
fn check_elevation() -> CheckResult {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token = HANDLE::default();
    if let Err(e) = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } {
        return CheckResult::fail(
            "Process elevation",
            format!("OpenProcessToken failed: {e}"),
            "Check process security token permissions.",
        );
    }

    let mut elevation = TOKEN_ELEVATION::default();
    let mut return_len = 0u32;
    let res = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut std::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut return_len,
        )
    };
    unsafe {
        let _ = CloseHandle(token);
    }

    match res {
        Ok(()) if elevation.TokenIsElevated != 0 => {
            CheckResult::pass("Process elevation", "Elevated (Administrator)")
        }
        Ok(()) => CheckResult::pass(
            "Process elevation",
            "Standard user (cannot inject SendInput into elevated/Admin windows due to UIPI)",
        ),
        Err(e) => CheckResult::fail(
            "Process elevation",
            format!("GetTokenInformation failed: {e}"),
            "Check process security token permissions.",
        ),
    }
}

#[cfg(not(windows))]
fn check_elevation() -> CheckResult {
    CheckResult::fail(
        "Process elevation",
        "Windows security token APIs unavailable on this OS",
        "Run rustsight on Windows.",
    )
}

#[cfg(windows)]
fn check_wgc() -> CheckResult {
    use windows::Graphics::Capture::GraphicsCaptureSession;
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    match GraphicsCaptureSession::IsSupported() {
        Ok(true) => CheckResult::pass("Windows Graphics Capture", "Supported"),
        Ok(false) => CheckResult::fail(
            "Windows Graphics Capture",
            "GraphicsCaptureSession::IsSupported() returned false",
            "Ensure Windows 10 1903+ with an active desktop session (not headless/Service) and updated GPU drivers.",
        ),
        Err(e) => CheckResult::fail(
            "Windows Graphics Capture",
            format!("Failed to query WGC support: {e}"),
            "Ensure Windows 10 1903+ with an active desktop session and updated GPU drivers.",
        ),
    }
}

#[cfg(not(windows))]
fn check_wgc() -> CheckResult {
    CheckResult::fail(
        "Windows Graphics Capture",
        "WGC is only available on Windows",
        "Run rustsight on Windows.",
    )
}

fn check_cargo_on_path() -> CheckResult {
    match Command::new("cargo").arg("--version").output() {
        Ok(out) if out.status.success() => {
            let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
            CheckResult::pass("Cargo on PATH", version)
        }
        Ok(out) => CheckResult::fail(
            "Cargo on PATH",
            format!("cargo --version exited with {}", out.status),
            "Reinstall Rust via rustup (winget install Rustlang.Rustup) and ensure %USERPROFILE%\\.cargo\\bin is on PATH.",
        ),
        Err(_) => CheckResult::fail(
            "Cargo on PATH",
            "cargo not found on PATH",
            "Install Rust via rustup (winget install Rustlang.Rustup) and add %USERPROFILE%\\.cargo\\bin to PATH.",
        ),
    }
}

#[cfg(windows)]
fn check_msvc_toolchain() -> CheckResult {
    // 1. Check active VS Developer Command Prompt environment variables.
    for var in ["VCToolsInstallDir", "VCINSTALLDIR"] {
        if let Ok(val) = std::env::var(var)
            && !val.trim().is_empty()
            && PathBuf::from(&val).exists()
        {
            return CheckResult::pass("MSVC toolchain", format!("Found via {var} ({val})"));
        }
    }

    // 2. Check cl.exe on PATH (unique to MSVC, unlike link.exe which collides with Git/GNU coreutils).
    if Command::new("cl.exe").output().is_ok() {
        return CheckResult::pass("MSVC toolchain", "cl.exe found on PATH");
    }

    // 3. Query Visual Studio Installer via vswhere.exe.
    let pf86 = std::env::var("ProgramFiles(x86)")
        .unwrap_or_else(|_| r"C:\Program Files (x86)".to_string());
    let vswhere = PathBuf::from(pf86)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");

    if vswhere.exists()
        && let Ok(out) = Command::new(&vswhere)
            .args([
                "-latest",
                "-products",
                "*",
                "-requiresAny",
                "-requires",
                "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                "-requires",
                "Microsoft.VisualStudio.Component.VC.Tools.ARM64",
                "-property",
                "installationPath",
            ])
            .output()
        && out.status.success()
    {
        let install_path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !install_path.is_empty() {
            let msvc_dir = PathBuf::from(&install_path)
                .join("VC")
                .join("Tools")
                .join("MSVC");
            if msvc_dir.exists() {
                return CheckResult::pass("MSVC toolchain", format!("Found at {install_path}"));
            }
        }
    }

    CheckResult::fail(
        "MSVC toolchain",
        "Visual Studio C++ Build Tools (MSVC) not found",
        "Install Visual Studio Build Tools with C++ support: winget install Microsoft.VisualStudio.2022.BuildTools --override \"--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended\"",
    )
}

#[cfg(not(windows))]
fn check_msvc_toolchain() -> CheckResult {
    CheckResult::fail(
        "MSVC toolchain",
        "MSVC toolchain check is Windows-only",
        "Run rustsight on Windows.",
    )
}
