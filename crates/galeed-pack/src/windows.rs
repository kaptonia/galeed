use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TARGET: &str = "x86_64-pc-windows-msvc";

pub const FONT_LICENCES: &[&str] = &["crates/galeed-ui/fonts/OFL-Inter.txt", "crates/galeed-ui/fonts/OFL-JetBrainsMono.txt", "crates/galeed-ui/fonts/OFL-NotoSansSC.txt"];

pub const ICON_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

pub struct PackageOutput {
    pub dir: PathBuf,
    pub msi: Option<PathBuf>,
    pub checksums: Option<PathBuf>,
}

pub fn arch_label(target: &str) -> Result<&'static str, String> {
    if target.starts_with("x86_64-") {
        Ok("x86_64")
    } else if target.starts_with("aarch64-") {
        Ok("aarch64")
    } else {
        Err(format!("unsupported Windows target architecture: {target}"))
    }
}

pub fn wix_arch(target: &str) -> Result<&'static str, String> {
    if target.starts_with("x86_64-") {
        Ok("x64")
    } else if target.starts_with("aarch64-") {
        Ok("arm64")
    } else {
        Err(format!("unsupported Windows target architecture: {target}"))
    }
}

pub fn msi_version(version: &str) -> Result<String, String> {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return Err(format!("invalid MSI version {version:?}: expected major.minor.patch"));
    }
    let nums: Vec<u32> = parts
        .iter()
        .map(|p| p.parse::<u32>().map_err(|_| format!("invalid MSI version {version:?}: {p:?} is not a number")))
        .collect::<Result<_, _>>()?;
    if nums[0] > 255 || nums[1] > 255 || nums[2] > 65535 || nums.get(3).is_some_and(|&n| n > 65535) {
        return Err(format!("MSI version {version:?} exceeds Windows Installer limits (255.255.65535)"));
    }
    Ok(parts.join("."))
}

pub fn build_ico(icons_dir: &Path) -> Result<Vec<u8>, String> {
    let mut pngs = Vec::with_capacity(ICON_SIZES.len());
    for size in ICON_SIZES {
        let file = icons_dir.join(format!("{size}.png"));
        let png = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let side = |at: usize| png.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
        if !png.starts_with(b"\x89PNG") || side(16) != Some(size) || side(20) != Some(size) {
            return Err(format!("{} is not a {size}x{size} PNG", file.display()));
        }
        pngs.push((size, png));
    }
    let count = pngs.len() as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6u32 + 16u32 * u32::from(count);
    for (size, png) in &pngs {
        let edge = if *size >= 256 { 0u8 } else { *size as u8 };
        let len = u32::try_from(png.len()).map_err(|_| format!("icon {size}x{size} is too large"))?;
        out.extend_from_slice(&[edge, edge, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset = offset.checked_add(len).ok_or_else(|| "icon file size overflow".to_string())?;
    }
    for (_, png) in &pngs {
        out.extend_from_slice(png);
    }
    Ok(out)
}

pub fn license_rtf(text: &str) -> String {
    let mut out = String::from("{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Consolas;}}\\fs18 ");
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    for ch in normalized.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\par\n"),
            c if c.is_ascii() => out.push(c),
            c => {
                let code = c as u32;
                let signed = if code <= 0x7fff { code as i32 } else { (code as i32) - 65536 };
                out.push_str(&format!("\\u{signed}?"));
            }
        }
    }
    out.push('}');
    out
}

pub fn wix_args(wxs: &Path, arch: &str, msi_ver: &str, stage_dir: &Path, icon_path: &Path, license_rtf: &Path, out_msi: &Path) -> Vec<String> {
    vec![
        "build".to_string(),
        wxs.display().to_string(),
        "-arch".to_string(),
        arch.to_string(),
        "-pdbtype".to_string(),
        "none".to_string(),
        "-ext".to_string(),
        "WixToolset.UI.wixext".to_string(),
        "-d".to_string(),
        format!("Version={msi_ver}"),
        "-d".to_string(),
        format!("StageDir={}", stage_dir.display()),
        "-d".to_string(),
        format!("IconPath={}", icon_path.display()),
        "-d".to_string(),
        format!("LicenseRtf={}", license_rtf.display()),
        "-o".to_string(),
        out_msi.display().to_string(),
    ]
}

fn version(root: &Path) -> Result<String, String> {
    let manifest = std::fs::read_to_string(root.join("crates/app/Cargo.toml")).map_err(|e| format!("crates/app/Cargo.toml: {e}"))?;
    manifest
        .lines()
        .find_map(|l| l.strip_prefix("version").map(|r| r.trim().trim_start_matches('=').trim().trim_matches('"').to_string()))
        .ok_or_else(|| "no version in crates/app/Cargo.toml".to_string())
}

pub fn remaps(root: &Path, target_dir: &Path) -> Vec<(PathBuf, &'static str)> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = var("HOME").or_else(|| var("USERPROFILE"));
    let mut out = Vec::new();
    if let Some(h) = home.clone() {
        out.push((h, "/home"));
    }
    if let Some(c) = var("CARGO_HOME").or_else(|| home.as_ref().map(|h| h.join(".cargo"))) {
        out.push((c, "/cargo"));
    }
    if let Some(r) = var("RUSTUP_HOME").or_else(|| home.as_ref().map(|h| h.join(".rustup"))) {
        out.push((r, "/rustup"));
    }
    out.push((root.to_path_buf(), "/galeed"));
    out.push((target_dir.to_path_buf(), "/target"));
    out
}

pub fn plain(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

pub fn encoded_flags(root: &Path, target_dir: &Path) -> String {
    let mut flags: Vec<String> = match std::env::var("CARGO_ENCODED_RUSTFLAGS") {
        Ok(e) if !e.is_empty() => e.split('\u{1f}').map(str::to_string).collect(),
        _ => std::env::var("RUSTFLAGS").map(|r| r.split_whitespace().map(str::to_string).collect()).unwrap_or_default(),
    };
    for (from, to) in remaps(root, target_dir) {
        flags.push(format!("--remap-path-prefix={}={to}", from.display()));
    }
    flags.join("\u{1f}")
}

pub fn with_static_runtime(target: &str, flags: String) -> String {
    if !target.ends_with("-msvc") {
        return flags;
    }
    if flags.is_empty() {
        return "-Ctarget-feature=+crt-static".to_string();
    }
    format!("{flags}\u{1f}-Ctarget-feature=+crt-static")
}

pub fn package(root: &Path, target: &str, out: &Path, with_msi: bool) -> Result<PackageOutput, String> {
    let root = &plain(root);
    let version = version(root)?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let target_dir = plain(&std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| root.join("target")));
    let built = Command::new(&cargo)
        .args(["build", "--release", "--locked", "--target", target, "-p", "app", "-p", "galeed-cli"])
        .args(["--features", "app/system-notifier"])
        .env_remove("RUSTFLAGS")
        .env("CARGO_ENCODED_RUSTFLAGS", with_static_runtime(target, encoded_flags(root, &target_dir)))
        .current_dir(root)
        .status()
        .map_err(|e| format!("{cargo}: {e}"))?;
    if !built.success() {
        return Err(format!("cargo build for {target} failed"));
    }
    let dir = lay_out(root, &target_dir.join(target).join("release"), target, out, &version)?;
    if !with_msi {
        return Ok(PackageOutput { dir, msi: None, checksums: None });
    }
    let msi = build_msi(root, &dir, target, out, &version)?;
    let checksums = write_checksums(out, target, &[&msi])?;
    Ok(PackageOutput {
        dir,
        msi: Some(msi),
        checksums: Some(checksums),
    })
}

pub fn lay_out(root: &Path, bin: &Path, target: &str, out: &Path, version: &str) -> Result<PathBuf, String> {
    let arch = arch_label(target)?;
    let at = out.join(format!("GALEED-{version}-windows-{arch}"));
    std::fs::create_dir_all(&at).map_err(|e| format!("{}: {e}", at.display()))?;
    let copy = |from: PathBuf, to: &str| std::fs::copy(&from, at.join(to)).map(|_| ()).map_err(|e| format!("{}: {e}", from.display()));
    copy(bin.join("app.exe"), "galeed-desk.exe")?;
    copy(bin.join("galeed.exe"), "galeed.exe")?;
    copy(root.join("LICENSE"), "LICENSE.txt")?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let fonts: Vec<PathBuf> = FONT_LICENCES.iter().map(|f| root.join(f)).collect();
    let notices = crate::notices::make(&cargo, &root.join("Cargo.toml"), target, &["app", "galeed-cli"], &fonts)?;
    std::fs::write(at.join("THIRD-PARTY-LICENSES.txt"), notices).map_err(|e| e.to_string())?;
    Ok(at)
}

pub fn build_msi(root: &Path, stage_dir: &Path, target: &str, out: &Path, version: &str) -> Result<PathBuf, String> {
    let arch = arch_label(target)?;
    let wix_arch = wix_arch(target)?;
    let msi_ver = msi_version(version)?;
    let wxs = root.join("packaging/windows/galeed.wxs");
    if !wxs.is_file() {
        return Err(format!("WiX manifest not found: {}", wxs.display()));
    }
    let work = out.join("windows-msi-work");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;

    let result = (|| -> Result<PathBuf, String> {
        let icon_path = work.join("galeed.ico");
        let ico = build_ico(&root.join("packaging/icon/hicolor"))?;
        std::fs::write(&icon_path, ico).map_err(|e| format!("{}: {e}", icon_path.display()))?;

        let license_text = std::fs::read_to_string(root.join("LICENSE")).map_err(|e| format!("LICENSE: {e}"))?;
        let rtf_path = work.join("LICENSE.rtf");
        std::fs::write(&rtf_path, license_rtf(&license_text)).map_err(|e| format!("{}: {e}", rtf_path.display()))?;

        let out_msi = out.join(format!("GALEED-{version}-windows-{arch}.msi"));
        let wix = std::env::var("GALEED_WIX").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "wix".to_string());
        let args = wix_args(&wxs, wix_arch, &msi_ver, stage_dir, &icon_path, &rtf_path, &out_msi);
        let status = Command::new(&wix).args(&args).current_dir(root).status().map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                format!(
                    "{wix} not found: install WiX Toolset v5 (`dotnet tool install --global wix --version 5.0.2` and `wix extension add --global WixToolset.UI.wixext/5.0.2`), or pass --no-msi"
                )
            } else {
                format!("{wix}: {e}")
            }
        })?;
        if !status.success() {
            return Err(format!("{wix} build failed for {target}"));
        }
        Ok(out_msi)
    })();

    let _ = std::fs::remove_dir_all(&work);
    result
}

pub fn write_checksums(out: &Path, target: &str, files: &[&Path]) -> Result<PathBuf, String> {
    let arch = arch_label(target)?;
    let mut lines = String::new();
    for file in files {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| format!("invalid file name: {}", file.display()))?;
        lines.push_str(&format!("{}  {name}\n", crate::sha256::hex(&bytes)));
    }
    let path = out.join(format!("SHA256SUMS-windows-{arch}.txt"));
    std::fs::write(&path, lines).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_narrower_place_is_mapped_later() {
        let (root, target) = (std::path::Path::new("/w/galeed"), std::path::Path::new("/w/galeed/target"));
        let m = super::remaps(root, target);
        let names: Vec<&str> = m.iter().map(|(_, to)| *to).collect();
        assert_eq!(names.last(), Some(&"/target"));
        assert!(names.contains(&"/galeed"));
        if names.contains(&"/home") {
            assert_eq!(names.first(), Some(&"/home"));
        }
        assert!(super::encoded_flags(root, target).contains("--remap-path-prefix=/w/galeed=/galeed"));
        assert_eq!(super::plain(std::path::Path::new("/w/galeed/crates/galeed-pack/../..")), std::path::Path::new("/w/galeed"));
    }

    #[test]
    fn the_runtime_is_linked_in_on_msvc_only() {
        assert_eq!(super::with_static_runtime("x86_64-pc-windows-msvc", "a\u{1f}b".into()), "a\u{1f}b\u{1f}-Ctarget-feature=+crt-static");
        assert_eq!(super::with_static_runtime("x86_64-pc-windows-msvc", String::new()), "-Ctarget-feature=+crt-static");
        assert_eq!(super::with_static_runtime("x86_64-pc-windows-gnu", "a".into()), "a");
    }

    #[test]
    fn arch_and_wix_arch_map_supported_targets() {
        assert_eq!(super::arch_label("x86_64-pc-windows-msvc").unwrap(), "x86_64");
        assert_eq!(super::wix_arch("x86_64-pc-windows-msvc").unwrap(), "x64");
        assert_eq!(super::arch_label("aarch64-pc-windows-msvc").unwrap(), "aarch64");
        assert_eq!(super::wix_arch("aarch64-pc-windows-msvc").unwrap(), "arm64");
        assert!(super::arch_label("i686-pc-windows-msvc").is_err());
        assert!(super::wix_arch("i686-pc-windows-msvc").is_err());
    }

    #[test]
    fn msi_version_validates_and_strips_prerelease() {
        assert_eq!(super::msi_version("0.1.2").unwrap(), "0.1.2");
        assert_eq!(super::msi_version("0.1.2-rc.1").unwrap(), "0.1.2");
        assert_eq!(super::msi_version("1.2.3.4+meta").unwrap(), "1.2.3.4");
        assert!(super::msi_version("256.0.0").is_err());
        assert!(super::msi_version("0.1").is_err());
        assert!(super::msi_version("0.1.abc").is_err());
    }

    #[test]
    fn ico_is_assembled_from_hicolor_pngs() {
        let icons = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/icon/hicolor");
        let ico = super::build_ico(&icons).expect("build ico");
        assert_eq!(&ico[0..2], &0u16.to_le_bytes());
        assert_eq!(&ico[2..4], &1u16.to_le_bytes());
        let count = u16::from_le_bytes([ico[4], ico[5]]);
        assert_eq!(usize::from(count), super::ICON_SIZES.len());
        for (i, &size) in super::ICON_SIZES.iter().enumerate() {
            let entry = &ico[6 + i * 16..6 + (i + 1) * 16];
            let expected_edge = if size >= 256 { 0u8 } else { size as u8 };
            assert_eq!(entry[0], expected_edge);
            assert_eq!(entry[1], expected_edge);
            let len = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
            let off = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
            assert!(ico[off..off + len].starts_with(b"\x89PNG"));
        }
    }

    #[test]
    fn license_rtf_escapes_special_characters_and_newlines() {
        let rtf = super::license_rtf("MIT {a\\b}\r\nLine 2");
        assert!(rtf.starts_with("{\\rtf1\\ansi"));
        assert!(rtf.ends_with('}'));
        assert!(rtf.contains("MIT \\{a\\\\b\\}\\par\nLine 2"));
    }

    #[test]
    fn checksums_match_sha256_format() {
        let dir = std::env::temp_dir().join(format!("galeed-pack-msi-sum-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let msi = dir.join("GALEED-0.1.2-windows-x86_64.msi");
        std::fs::write(&msi, b"abc").unwrap();
        let sum_path = super::write_checksums(&dir, super::TARGET, &[msi.as_path()]).unwrap();
        assert_eq!(sum_path.file_name().and_then(|n| n.to_str()), Some("SHA256SUMS-windows-x86_64.txt"));
        let text = std::fs::read_to_string(&sum_path).unwrap();
        assert_eq!(text, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  GALEED-0.1.2-windows-x86_64.msi\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
