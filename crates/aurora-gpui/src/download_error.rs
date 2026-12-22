use super::*;
use gpui_component::{
    menu::{ContextMenuExt, PopupMenuItem},
    WindowExt,
};

#[derive(Clone)]
pub(super) struct DownloadError {
    pub summary: String,
    detail: String,
    url: Option<String>,
}

impl DownloadError {
    pub fn new(detail: String) -> Self {
        let mut lines = detail.lines().map(str::trim).filter(|s| !s.is_empty());
        let reason = lines.next().unwrap_or_default();
        let mut summary: String = reason.chars().take(72).collect();
        if reason.chars().count() > 72 {
            summary.push('…');
        }
        let url = std::iter::once(reason)
            .chain(lines)
            .find(|s| s.starts_with("https://") || s.starts_with("http://"))
            .map(str::to_owned);
        Self {
            summary,
            detail,
            url,
        }
    }

    // Keep paths and URLs literal and inert in the selectable rich text view.
    fn html(&self) -> String {
        self.detail
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| {
                let escaped = line
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                format!("<p>{escaped}</p>")
            })
            .collect()
    }
}

impl Desktop {
    pub(super) fn show_download_error(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(error) = self.download_error.clone() else {
            return;
        };
        let title = format!("{} · {}", self.text("模型下载失败"), self.download_model);
        let body = cx.new(|_| DownloadDialog {
            error,
            language: self.prefs.language.clone(),
            copied: None,
        });
        window.open_dialog(cx, move |dialog, window, _| {
            let size = window.viewport_size();
            dialog
                .w((size.width - px(56.)).min(px(600.)))
                .title(title.clone())
                .child(body.clone())
        });
    }
}

struct DownloadDialog {
    error: DownloadError,
    language: String,
    copied: Option<&'static str>,
}

impl Render for DownloadDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = |s| aurora_gpui::locale::text(&self.language, s);
        let text =
            TextView::html("download-message", self.error.html(), window, cx).selectable(true);
        let selection = text.clone();
        let detail = self.error.detail.clone();
        let copy = label("复制");
        let all = label("复制全部说明");
        div()
            .v_flex()
            .gap_3()
            .child(
                div().text_sm().child(label(
                    self.copied
                        .unwrap_or("可直接在下方拖选文字复制，或使用按钮一键复制。"),
                )),
            )
            .child(
                div()
                    .id("download-body")
                    .debug_selector(|| "download-body".into())
                    .max_h((window.viewport_size().height * 0.42).min(px(360.)))
                    .overflow_y_scroll()
                    .child(text)
                    .context_menu(move |menu, _, cx| {
                        let raw = selection.selected_text(cx).unwrap_or_default();
                        let detail = detail.clone();
                        menu.item(
                            PopupMenuItem::new(copy.clone())
                                .disabled(raw.is_empty())
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(raw.clone()))
                                }),
                        )
                        .item(PopupMenuItem::new(all.clone()).on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(detail.clone()))
                        }))
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .flex_wrap()
                    .when_some(self.error.url.clone(), |row, url| {
                        row.child(
                            Button::new("copy-url")
                                .debug_selector(|| "copy-url".into())
                                .outline()
                                .label(label("复制下载地址"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                                    this.copied = Some("已复制下载地址");
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("copy-details")
                            .debug_selector(|| "copy-details".into())
                            .outline()
                            .label(label("复制说明"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    this.error.detail.clone(),
                                ));
                                this.copied = Some("已复制说明");
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("close-download")
                            .debug_selector(|| "close-download".into())
                            .primary()
                            .label(label("关闭"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::DownloadError;
    #[test]
    fn download_error_preserves_literal_text_and_limits_summary() {
        let error = DownloadError::new(
            "网络中断。\r\n\r\nhttps://host/a_b?a=1&b=2\nC:\\a_b\\<file>".into(),
        );
        assert_eq!(error.summary, "网络中断。");
        assert_eq!(error.url.as_deref(), Some("https://host/a_b?a=1&b=2"));
        assert_eq!(
            error.html(),
            "<p>网络中断。</p><p>https://host/a_b?a=1&amp;b=2</p><p>C:\\a_b\\&lt;file&gt;</p>"
        );
        let long = DownloadError::new("错".repeat(100));
        assert_eq!(long.summary, format!("{}…", "错".repeat(72)));
        assert!(long.url.is_none());
        let first_line_url = DownloadError::new("https://example.org/model.gguf\n下载失败".into());
        assert_eq!(first_line_url.url.as_deref(), Some("https://example.org/model.gguf"));
    }
}
