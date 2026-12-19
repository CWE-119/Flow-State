use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/flow-state.ico");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "2.0.1".into());
    let (major, minor, patch) = parse_version(&version);

    let manifest_path = out_dir.join("flowstate.manifest");
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="{major}.{minor}.{patch}.0" processorArchitecture="*" name="FlowState.Desktop" type="win32"/>
  <description>Flow State — Local-first academic and technical workspace</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
      <supportedOS Id="{{1f676c76-80e1-4239-95bb-83d0f6d0da78}}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
</assembly>
"#
    );
    std::fs::write(&manifest_path, manifest).expect("write Windows manifest");

    let icon_path = manifest_dir.join("assets").join("flow-state.ico");
    let escaped_icon = escape_rc_path(&icon_path);
    let manifest_rc_line = if target_env == "msvc" {
        String::new()
    } else {
        format!("1 24 \"{}\"\n", escape_rc_path(&manifest_path))
    };

    let rc_path = out_dir.join("flowstate.rc");
    let rc_source = format!(
        r#"1 ICON "{escaped_icon}"
{manifest_rc_line}1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Flow State\0"
      VALUE "FileDescription", "Flow State — Local-first Academic and Technical Workspace\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "InternalName", "flowstate\0"
      VALUE "LegalCopyright", "Copyright (c) Flow State contributors (AGPL-3.0-or-later)\0"
      VALUE "OriginalFilename", "flowstate.exe\0"
      VALUE "ProductName", "Flow State\0"
      VALUE "ProductVersion", "{version}\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    std::fs::write(&rc_path, rc_source).expect("write Windows resource script");

    if target_env == "msvc" {
        // Embed our asInvoker/Win10-11 manifest cleanly through MSVC link.exe.
        println!("cargo:rustc-link-arg-bin=flowstate=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=flowstate=/MANIFESTINPUT:{}",
            manifest_path.display()
        );
    }

    let res_path = out_dir.join("flowstate.res");
    if compile_resources(&rc_path, &res_path, &target_env, &target_arch) {
        println!("cargo:rustc-link-arg-bin=flowstate={}", res_path.display());
    }
}

fn parse_version(version: &str) -> (u16, u16, u16) {
    let core = version.split('-').next().unwrap_or("2.0.1");
    let mut parts = core.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(2);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

fn escape_rc_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}

fn compile_resources(rc_path: &Path, res_path: &Path, target_env: &str, target_arch: &str) -> bool {
    if target_env == "msvc" {
        if let Some(rc_exe) = find_rc_exe(target_arch) {
            let status = Command::new(&rc_exe)
                .arg("/nologo")
                .arg("/fo")
                .arg(res_path)
                .arg(rc_path)
                .status();
            if status.is_ok_and(|s| s.success()) {
                return true;
            }
            panic!(
                "Failed to compile Windows resources with {}",
                rc_exe.display()
            );
        }
        println!("cargo:warning=Windows SDK rc.exe not found; skipping PE icon/version resource");
        return false;
    }

    for tool in ["x86_64-w64-mingw32-windres", "windres", "llvm-rc"] {
        let mut cmd = Command::new(tool);
        if tool == "llvm-rc" {
            cmd.arg("/FO").arg(res_path).arg(rc_path);
        } else {
            cmd.arg(rc_path)
                .arg("-O")
                .arg("coff")
                .arg("-o")
                .arg(res_path);
        }
        if cmd.status().is_ok_and(|s| s.success()) {
            return true;
        }
    }
    println!("cargo:warning=No Windows resource compiler found; skipping PE icon/version resource");
    false
}

fn find_rc_exe(target_arch: &str) -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let arch_dir = match target_arch {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };
    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = std::fs::read_dir(kits_root).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for dir in versions.into_iter().rev() {
        let candidate = dir.join(arch_dir).join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
