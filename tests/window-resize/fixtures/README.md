# GPUI Windows resource fixture

`gpui.rc` and `gpui.manifest.xml` are copied from GPUI 0.2.2's
`resources/windows/` directory (Apache-2.0; see
`../../../crates/aurora-gpui/assets/GPUI-LICENSE-APACHE.txt`). The RC path is
adjusted to this fixture directory.

The fast Windows test links this manifest through `embed-resource`, matching
GPUI's build script, and adds the app icon/version resource through the shared
production helper. This exercises both resource libraries in a single executable
without compiling GPUI or opening a window. It verifies Common Controls v6,
PerMonitorV2, the icon and the package version strings.
