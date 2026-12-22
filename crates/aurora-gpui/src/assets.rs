//! Small vector assets compiled into the executable; no runtime network fonts.
use gpui::{AssetSource, SharedString};
use std::borrow::Cow;
pub struct Assets {
    pub data: std::path::PathBuf,
}
impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        match path {
            "bloom-background-light.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/bloom-background-light.svg"
                ))))
            }
            "bloom-background-dark.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/bloom-background-dark.svg"
                ))))
            }
            "bloom-welcome-light.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/bloom-welcome-light.svg"
                ))))
            }
            "bloom-welcome-dark.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/bloom-welcome-dark.svg"
                ))))
            }
            "bloom-orb.png" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/bloom-orb.png"
                ))))
            }
            "icons/search.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!("../assets/search.svg"))))
            }
            "icons/languages.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/languages.svg"
                ))))
            }
            "icons/book-open.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/book-open.svg"
                ))))
            }
            "icons/graduation-cap.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/graduation-cap.svg"
                ))))
            }
            "icons/settings-2.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/settings-2.svg"
                ))))
            }
            "icons/volume.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!("../assets/volume.svg"))))
            }
            // GTK 风格窗口按钮图标（Linux 客户端装饰标题栏使用）。
            "icons/window-controls/window-minimize.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/icons/window-controls/window-minimize.svg"
                ))))
            }
            "icons/window-controls/window-maximize.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/icons/window-controls/window-maximize.svg"
                ))))
            }
            "icons/window-controls/window-restore.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/icons/window-controls/window-restore.svg"
                ))))
            }
            "icons/window-controls/window-close.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/icons/window-controls/window-close.svg"
                ))))
            }
            "aurora-logo.png" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../../../assets/icons/icon.png"
                ))))
            }
            "wechat.jpg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../../../assets/support/IMG_2816.JPG"
                ))))
            }
            "alipay.jpg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../../../assets/support/IMG_2817.JPG"
                ))))
            }
            _ => {}
        }
        if path
            .strip_prefix("pairing-")
            .and_then(|p| p.strip_suffix(".svg"))
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        {
            return Ok(std::fs::read(self.data.join("gpui-pairing.svg"))
                .ok()
                .map(Cow::Owned));
        }
        let shape = match path {
            "icons/plus.svg" => r#"<path d="M12 3v18M3 12h18"/>"#,
            "icons/chevron-down.svg" => r#"<path d="m6 9 6 6 6-6"/>"#,
            "icons/chevron-right.svg" => r#"<path d="m9 6 6 6-6 6"/>"#,
            "icons/window-minimize.svg" => r#"<path d="M4 12h16"/>"#,
            "icons/window-maximize.svg" => {
                r#"<rect x="5" y="5" width="14" height="14" rx="1.5"/>"#
            }
            "icons/window-restore.svg" => {
                r#"<path d="M9 5V4.5A1.5 1.5 0 0 1 10.5 3h9A1.5 1.5 0 0 1 21 4.5v9A1.5 1.5 0 0 1 19.5 15H19"/><rect x="3" y="8" width="13" height="13" rx="1.5"/>"#
            }
            "icons/window-close.svg" => r#"<path d="m5 5 14 14M19 5 5 19"/>"#,
            "icons/check.svg" => r#"<path d="m4 12 5 5L20 6"/>"#,
            "icons/close.svg" => r#"<path d="m6 6 12 12M18 6 6 18"/>"#,
            _ => return gpui_component_assets::Assets.load(path),
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{shape}</svg>"#).into_bytes())))
    }
    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut items = gpui_component_assets::Assets.list(path)?;
        if matches!(path.trim_end_matches('/'), "" | "." | "icons" | "icons/window-controls") {
            items.extend(
                [
                    "icons/window-controls/window-minimize.svg",
                    "icons/window-controls/window-maximize.svg",
                    "icons/window-controls/window-restore.svg",
                    "icons/window-controls/window-close.svg",
                ]
                .map(SharedString::from),
            );
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_icons_are_available_offline() {
        let assets = Assets {
            data: std::env::temp_dir(),
        };
        for path in assets.list("icons/").unwrap() {
            assert!(assets.load(&path).unwrap().is_some(), "Missing {path}");
        }
        assert!(assets.load("icons/loader-circle.svg").unwrap().is_some());
        assert!(assets.load("icons/chevrons-up-down.svg").unwrap().is_some());
        for path in [
            "icons/window-controls/window-minimize.svg",
            "icons/window-controls/window-maximize.svg",
            "icons/window-controls/window-restore.svg",
            "icons/window-controls/window-close.svg",
        ] {
            assert!(assets.load(path).unwrap().is_some(), "Missing {path}");
        }
    }
}
