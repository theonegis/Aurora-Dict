#!/usr/bin/env python3
"""Package the native GPUI executable; no WebView or frontend build is involved.

All staging stays in a TemporaryDirectory. Final installers are retained in --out.
Run on the target operating system after building its executable and sidecar.
"""
import argparse
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
TARGETS = {
    "aarch64-apple-darwin": ("macos", "aarch64"),
    "x86_64-apple-darwin": ("macos", "x64"),
    "x86_64-pc-windows-msvc": ("windows", "x64"),
    "x86_64-unknown-linux-gnu": ("linux", "amd64"),
}


def run(*args):
    subprocess.run([str(arg) for arg in args], check=True)


def payload(destination, executable, sidecar):
    destination.mkdir(parents=True, exist_ok=True)
    windows = executable.suffix == ".exe"
    binary = destination / ("aurora-dict.exe" if windows else "aurora-dict")
    engine = destination / ("llama-server.exe" if windows else "llama-server")
    shutil.copy2(executable, binary)
    shutil.copy2(sidecar, engine)
    binary.chmod(0o755)
    engine.chmod(0o755)
    resources = destination / "resources"
    resources.mkdir()
    for name in ("ecdict-sqlite-28.zip", "ECDICT-LICENSE.txt"):
        shutil.copy2(ROOT / "resources" / name, resources / name)
    shutil.copy2(ROOT / "LICENSE", destination / "LICENSE.txt")
    # Keep upstream licence notices beside the application.
    shutil.copy2(ROOT / "crates/aurora-gpui/vendor/gpui-component/LICENSE-APACHE",
                 destination / "GPUI-COMPONENT-LICENSE.txt")
    for name in ("FONT-AWESOME-LICENSE.txt", "GPUI-LICENSE-APACHE.txt", "LLAMA-CPP-LICENSE.txt"):
        shutil.copy2(ROOT / "crates/aurora-gpui/assets" / name, destination / name)
    shutil.copy2(ROOT / "crates/aurora-gpui/vendor/xattr/LICENSE-MIT", destination / "XATTR-LICENSE.txt")
    return binary, engine


def package_mac(stage, out, version, arch, executable, sidecar, app_only):
    app = stage / "Aurora Dict.app"
    contents = app / "Contents"
    binaries = contents / "MacOS"
    binary, engine = payload(binaries, executable, sidecar)
    resources = contents / "Resources"
    resources.mkdir()
    # Keep the resource lookup independent of the caller's working directory.
    shutil.move(str(binaries / "resources"), resources / "resources")
    for name in ("LICENSE.txt", "GPUI-COMPONENT-LICENSE.txt", "FONT-AWESOME-LICENSE.txt", "GPUI-LICENSE-APACHE.txt", "LLAMA-CPP-LICENSE.txt", "XATTR-LICENSE.txt"):
        shutil.move(str(binaries / name), resources / name)
    shutil.copy2(ROOT / "assets/icons/icon.icns", resources / "aurora.icns")
    with (contents / "Info.plist").open("wb") as file:
        plistlib.dump({
            "CFBundleExecutable": "aurora-dict", "CFBundleIdentifier": "com.aurora.dictionary",
            "CFBundleName": "Aurora Dict", "CFBundleDisplayName": "Aurora Dict",
            "CFBundlePackageType": "APPL", "CFBundleIconFile": "aurora.icns",
            "CFBundleVersion": version, "CFBundleShortVersionString": version,
            "LSMinimumSystemVersion": "15.0", "NSHighResolutionCapable": True,
            "NSLocalNetworkUsageDescription": "与您配对的手机在局域网内同步生词本。",
            "NSBonjourServices": ["_aurora-sync._tcp"],
        }, file)
    # Inner executable first, then the complete bundle. Ad-hoc signing matches
    # the existing unsigned distribution; this is not Apple notarization.
    for path in (engine, binary, app):
        run("codesign", "--force", "--sign", "-", path)
    run("codesign", "--verify", "--deep", "--strict", app)
    if app_only:
        result = out / app.name
        if result.exists():
            raise FileExistsError(f"Output already exists: {result}")
        shutil.copytree(app, result)
        return [result]
    (stage / "Applications").symlink_to("/Applications", target_is_directory=True)
    result = out / f"aurora-dict_{version}_macos_{arch}.dmg"
    run("hdiutil", "create", "-volname", "Aurora Dict", "-srcfolder", stage,
        "-ov", "-format", "UDZO", result)
    return [result]


def nsis_quote(value):
    return str(value).replace("$", "$$").replace('"', '$\\"')


def package_windows(stage, out, version, executable, sidecar):
    application = stage / "application"
    payload(application, executable, sidecar)
    result = out / f"aurora-dict_{version}_windows_x64_setup.exe"
    # Per-user installation does not need administrator privileges. Never remove
    # the SQLite data directory when uninstalling or upgrading.
    installed_files = sorted(p.relative_to(application) for p in application.rglob("*") if p.is_file())
    installed_directories = sorted((p.relative_to(application) for p in application.rglob("*") if p.is_dir()), key=lambda p:len(p.parts), reverse=True)
    uninstall_files = "\n".join('  Delete "$INSTDIR\\' + nsis_quote(str(p).replace("/", "\\")) + '"' for p in installed_files)
    uninstall_directories = "\n".join('  RMDir "$INSTDIR\\' + nsis_quote(str(p).replace("/", "\\")) + '"' for p in installed_directories)
    script = stage / "installer.nsi"
    script.write_text(f'''Unicode true
!include "MUI2.nsh"
Name "Aurora Dict"
OutFile "{nsis_quote(result)}"
InstallDir "$LOCALAPPDATA\\Programs\\Aurora Dict"
InstallDirRegKey HKCU "Software\\AuroraDict" "InstallDir"
RequestExecutionLevel user
Icon "{nsis_quote(ROOT / 'assets/icons/icon.ico')}"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"
Section "Aurora Dict"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /r "{nsis_quote(application)}\\*"
  WriteUninstaller "$INSTDIR\\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\\Aurora Dict.lnk" "$INSTDIR\\aurora-dict.exe"
  CreateShortcut "$DESKTOP\\Aurora Dict.lnk" "$INSTDIR\\aurora-dict.exe"
  WriteRegStr HKCU "Software\\AuroraDict" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\AuroraDict" "DisplayName" "Aurora Dict"
  WriteRegStr HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\AuroraDict" "DisplayVersion" "{version}"
  WriteRegStr HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\AuroraDict" "UninstallString" '$\\"$INSTDIR\\Uninstall.exe$\\"'
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\\Aurora Dict.lnk"
  Delete "$DESKTOP\\Aurora Dict.lnk"
  DeleteRegKey HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\AuroraDict"
  DeleteRegKey HKCU "Software\\AuroraDict"
{uninstall_files}
  Delete "$INSTDIR\\Uninstall.exe"
{uninstall_directories}
  RMDir "$INSTDIR"
SectionEnd
''', encoding="utf-8")
    run(os.environ.get("MAKENSIS", "makensis"), script)
    return [result]


def linux_tree(stage, executable, sidecar):
    root = stage / "root"
    payload(root / "usr/lib/aurora-dict", executable, sidecar)
    applications = root / "usr/share/applications"
    applications.mkdir(parents=True)
    (applications / "aurora-dict.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=Aurora Dict\nName[zh_CN]=极光字典\n"
        "Exec=/usr/bin/aurora-dict\nIcon=aurora-dict\nTerminal=false\nCategories=Education;Dictionary;\n", encoding="utf-8")
    icon = root / "usr/share/icons/hicolor/256x256/apps/aurora-dict.png"
    icon.parent.mkdir(parents=True)
    shutil.copy2(ROOT / "assets/icons/128x128@2x.png", icon)
    launcher = root / "usr/bin/aurora-dict"
    launcher.parent.mkdir(parents=True)
    launcher.write_text('#!/bin/sh\nexec /usr/lib/aurora-dict/aurora-dict "$@"\n', encoding="utf-8")
    launcher.chmod(0o755)
    return root


def package_linux(stage, out, version, executable, sidecar):
    root = linux_tree(stage, executable, sidecar)
    control = root / "DEBIAN"
    control.mkdir()
    (control / "control").write_text(
        f"Package: aurora-dict\nVersion: {version}\nArchitecture: amd64\n"
        "Maintainer: TheOneGIS <614106917@qq.com>\nSection: education\nPriority: optional\n"
        "Depends: libc6 (>= 2.35), libstdc++6 (>= 12), libasound2, libfontconfig1, libfreetype6, libx11-6, libx11-xcb1, libxcb1, "
        "libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libvulkan1, espeak-ng, xdg-utils, xdg-desktop-portal, xdg-desktop-portal-gtk\n"
        "Description: Offline dictionary, local AI and portable vocabulary notes\n", encoding="utf-8")
    deb = out / f"aurora-dict_{version}_linux_amd64.deb"
    run("dpkg-deb", "--root-owner-group", "--build", root, deb)
    shutil.rmtree(control)
    rpm_root = stage / "rpm"
    for name in ("BUILD", "RPMS", "SOURCES", "SPECS", "SRPMS", "BUILDROOT"):
        (rpm_root / name).mkdir(parents=True)
    spec = rpm_root / "SPECS/aurora-dict.spec"
    spec.write_text(f'''Name: aurora-dict
Version: {version}
Release: 1
Summary: Offline dictionary, local AI and vocabulary notes
License: LicenseRef-PolyForm-Noncommercial-1.0.0
BuildArch: x86_64
Requires: glibc >= 2.35, libstdc++ >= 12, alsa-lib, fontconfig, freetype, libX11, libxcb, libxkbcommon, libxkbcommon-x11, wayland, vulkan-loader, espeak-ng, xdg-utils, xdg-desktop-portal, xdg-desktop-portal-gtk
%description
Aurora Dict native desktop application with local AI and LAN vocabulary sync.
%prep
%build
%install
mkdir -p "%{{buildroot}}"
cp -a "{root}/." "%{{buildroot}}/"
%files
/usr/bin/aurora-dict
/usr/lib/aurora-dict
/usr/share/applications/aurora-dict.desktop
/usr/share/icons/hicolor/256x256/apps/aurora-dict.png
''', encoding="utf-8")
    run("rpmbuild", "--define", f"_topdir {rpm_root}", "--define", "_build_id_links none",
        "--define", "__os_install_post %{nil}", "-bb", spec)
    built = list((rpm_root / "RPMS").rglob("*.rpm"))
    if len(built) != 1:
        raise RuntimeError("Expected exactly one RPM")
    rpm = out / f"aurora-dict_{version}_linux_x86_64.rpm"
    shutil.copy2(built[0], rpm)
    return [deb, rpm]


def main():
    parser = argparse.ArgumentParser(__doc__)
    parser.add_argument("--target", choices=TARGETS, required=True)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--sidecar", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--app-only", action="store_true", help="macOS local test bundle")
    args = parser.parse_args()
    for file in (args.executable, args.sidecar):
        if not file.is_file() or file.stat().st_size < 1024:
            parser.error(f"Missing executable: {file}")
    import re
    manifest = (ROOT / "crates/aurora-gpui/Cargo.toml").read_text(encoding="utf-8")
    version = re.search(r'^version = "([0-9]+\.[0-9]+\.[0-9]+)"', manifest, re.M).group(1)
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    platform, arch = TARGETS[args.target]
    with tempfile.TemporaryDirectory(prefix="aurora-gpui-package-") as directory:
        stage = Path(directory)
        if platform == "macos":
            results = package_mac(stage, args.out, version, arch, args.executable, args.sidecar, args.app_only)
        elif platform == "windows":
            results = package_windows(stage, args.out, version, args.executable, args.sidecar)
        else:
            results = package_linux(stage, args.out, version, args.executable, args.sidecar)
    for result in results:
        print(result)


if __name__ == "__main__":
    main()
