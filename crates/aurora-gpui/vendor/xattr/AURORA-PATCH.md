# Aurora compatibility patch

Upstream: xattr 0.2.3, https://github.com/Stebalien/xattr , MIT/Apache-2.0 (both licence files retained).

GPUI 0.2.2 → gpui_http_client → zed-async-tar still selects xattr 0.2.3. Modern libc no longer exposes the Linux ENOATTR alias. `src/sys/mod.rs` uses ENODATA for missing attributes on Linux/Android, preserving the existing BSD/macOS constant. Public APIs and other upstream source remain unchanged.

Validation uses the upstream attribute get/set/list/remove tests plus native application builds.
