"""Installer regression checks. No installers run and no user data is touched."""
import importlib.util
from pathlib import Path
import plistlib
import shutil
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("package_gpui", Path(__file__).resolve().parents[1] / "scripts/package-gpui.py")
package = importlib.util.module_from_spec(spec)
spec.loader.exec_module(package)


class PackagingTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        for name in ("resources/ecdict-sqlite-28.zip", "resources/ECDICT-LICENSE.txt",
                     "LICENSE", "crates/aurora-gpui/vendor/gpui-component/LICENSE-APACHE",
                     "crates/aurora-gpui/vendor/xattr/LICENSE-MIT",
                     "crates/aurora-gpui/assets/FONT-AWESOME-LICENSE.txt",
                     "crates/aurora-gpui/assets/GPUI-LICENSE-APACHE.txt",
                     "crates/aurora-gpui/assets/LLAMA-CPP-LICENSE.txt",
                     "assets/icons/icon.icns", "assets/icons/icon.ico", "assets/icons/128x128@2x.png"):
            path = self.root / "source" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"test resource")
        self.stage = self.root / "stage"
        self.stage.mkdir()
        self.out = self.root / "out"
        self.out.mkdir()
        self.executable = self.root / "aurora-gpui"
        self.executable.write_bytes(b"test executable")
        self.sidecar = self.root / "llama-server"
        self.sidecar.write_bytes(b"test inference engine")
        root_patch = patch.object(package, "ROOT", self.root / "source")
        root_patch.start()
        self.addCleanup(root_patch.stop)

    def test_mac_bundle_owns_resources_and_keeps_local_network_permission(self):
        with patch.object(package, "run") as run:
            app = package.package_mac(self.stage, self.out, "2.2.0", "aarch64", self.executable, self.sidecar, True)[0]
        contents = app / "Contents"
        plist = plistlib.loads((contents / "Info.plist").read_bytes())
        self.assertEqual(plist["LSMinimumSystemVersion"], "15.0")
        self.assertIn("_aurora-sync._tcp", plist["NSBonjourServices"])
        self.assertTrue((contents / "Resources/resources/ecdict-sqlite-28.zip").is_file())
        self.assertTrue((contents / "MacOS/llama-server").is_file())
        for name in ("GPUI-LICENSE-APACHE.txt", "LLAMA-CPP-LICENSE.txt", "FONT-AWESOME-LICENSE.txt", "XATTR-LICENSE.txt"):
            self.assertTrue((contents / "Resources" / name).is_file())
        self.assertEqual(run.call_args_list[-1].args[:4], ("codesign", "--verify", "--deep", "--strict"))

    def test_windows_uninstall_removes_only_the_manifest_files(self):
        executable = self.executable.with_suffix(".exe")
        self.executable.rename(executable)
        with patch.object(package, "run"):
            package.package_windows(self.stage, self.out, "2.2.0", executable, self.sidecar)
        script = (self.stage / "installer.nsi").read_text(encoding="utf-8")
        uninstall = script.split('Section "Uninstall"', 1)[1]
        self.assertNotIn("RMDir /r", uninstall)
        self.assertNotIn('Delete "$INSTDIR\\*', uninstall)
        self.assertIn('Delete "$INSTDIR\\aurora-dict.exe"', uninstall)
        self.assertIn('Delete "$INSTDIR\\resources\\ecdict-sqlite-28.zip"', uninstall)
        self.assertNotIn("AppData\\Roaming", uninstall)

    @unittest.skipUnless(shutil.which("makensis"), "NSIS compiler is optional for local syntax validation")
    def test_nsis_compiler_accepts_the_actual_generated_script(self):
        icon = Path(__file__).resolve().parents[1] / "assets/icons/icon.ico"
        shutil.copy2(icon,self.root / "source/assets/icons/icon.ico")
        executable = self.executable.with_suffix(".exe")
        self.executable.rename(executable)
        result = package.package_windows(self.stage,self.out,"2.2.0",executable,self.sidecar)[0]
        self.assertGreater(result.stat().st_size,1024)

    def test_linux_launcher_and_data_are_installed_to_distinct_locations(self):
        root = package.linux_tree(self.stage, self.executable, self.sidecar)
        self.assertIn('/usr/lib/aurora-dict/aurora-dict "$@"', (root / "usr/bin/aurora-dict").read_text(encoding="utf-8"))
        self.assertTrue((root / "usr/lib/aurora-dict/resources/ecdict-sqlite-28.zip").is_file())
        self.assertIn("Icon=aurora-dict", (root / "usr/share/applications/aurora-dict.desktop").read_text(encoding="utf-8"))
        self.assertFalse((root / "home").exists())


    def test_metadata_uses_utf8_even_with_a_windows_legacy_encoding(self):
        write_text = Path.write_text
        def legacy_default(path, text, encoding=None, errors=None, newline=None):
            return write_text(path, text, encoding=encoding or "cp1252", errors=errors, newline=newline)
        with patch.object(Path, "write_text", legacy_default):
            root = package.linux_tree(self.stage, self.executable, self.sidecar)
        desktop = (root / "usr/share/applications/aurora-dict.desktop").read_text(encoding="utf-8")
        self.assertIn("Name[zh_CN]=极光字典", desktop)


if __name__ == "__main__":
    unittest.main()
