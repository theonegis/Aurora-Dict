use super::*;
use crate::scroll_overlay::scroll_overlay;
use aurora_gpui::preferences::SOURCE_NAMES;
use gpui_component::button::ButtonGroup;
use gpui_component::menu::{ContextMenuExt, DropdownMenu, PopupMenuItem};
use gpui_component::{Disableable, Icon, Selectable, Sizable};

#[derive(Clone)]
struct SourceDrag {
    source: usize,
    title: String,
}
impl Render for SourceDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_3()
            .bg(rgb(0xe1eeee))
            .text_color(rgb(0x087977))
            .rounded(px(8.))
            .child(self.title.clone())
    }
}
impl Desktop {
    pub(super) fn text(&self, value: &str) -> String {
        aurora_gpui::locale::text(&self.prefs.language, value)
    }
    fn format_text(&self, template: &str, values: &[&str]) -> String {
        aurora_gpui::locale::format(&self.prefs.language, template, values)
    }
    fn surface(&self, alpha: f32) -> Hsla {
        Hsla::from(rgb(if self.prefs.dark { 0x18303b } else { 0xffffff })).alpha(alpha)
    }
    fn edge(&self) -> Hsla {
        Hsla::from(rgb(if self.prefs.dark { 0xadc5cb } else { 0x16383e }))
            .alpha(if self.prefs.dark { 0.21 } else { 0.11 })
    }
    fn line(&self) -> Hsla {
        Hsla::from(rgb(if self.prefs.dark { 0xadd5d6 } else { 0x26545b }))
            .alpha(if self.prefs.dark { 0.21 } else { 0.17 })
    }
    fn soft_accent(&self) -> Hsla {
        Hsla::from(rgb(self.prefs.accent())).alpha(if self.prefs.dark { 0.14 } else { 0.11 })
    }
    fn choice_button(&self, id: impl Into<ElementId>, selected: bool) -> Button {
        Button::new(id)
            .shadow_none()
            .border_color(self.line())
            .selected(selected)
            .when(selected, |b| {
                // Keep a locked-in answer legible even when the group is disabled.
                let accent = rgb(self.prefs.accent());
                let luma = 0.299 * accent.r + 0.587 * accent.g + 0.114 * accent.b;
                b.primary()
                    .bg(accent)
                    .text_color(rgb(if luma > 0.5 { 0x102830 } else { 0xffffff }))
            })
    }
    fn caption_background(&self) -> Background {
        if self.prefs.dark {
            let dock = Hsla::from(rgb(0x152d36));
            let tint = Hsla::from(rgb(0x1e444a));
            linear_gradient(
                98.,
                linear_color_stop(tint, 0.),
                linear_color_stop(dock, 1.),
            )
            .into()
        } else {
            let dock = Hsla::from(rgb(0xf4faf9));
            let tint = dock.blend(Hsla::from(rgb(self.prefs.accent())).opacity(0.14));
            linear_gradient(
                98.,
                linear_color_stop(tint, 0.),
                linear_color_stop(dock, 1.),
            )
            .into()
        }
    }
    fn title_bar_border(&self) -> Hsla {
        if self.prefs.dark {
            Hsla::from(rgb(0xadd5d6)).alpha(0.16)
        } else {
            Hsla::from(rgb(0x16383e)).alpha(0.09)
        }
    }
    fn primary_background(&self) -> Background {
        linear_gradient(
            120.,
            linear_color_stop(
                rgb(if self.prefs.dark {
                    0xa1ecdc
                } else {
                    self.prefs.theme
                }),
                0.,
            ),
            linear_color_stop(
                rgb(if self.prefs.dark {
                    0x7dcadb
                } else if self.prefs.theme == 0x087977 {
                    0x0c666e
                } else {
                    self.prefs.theme
                }),
                1.,
            ),
        )
        .into()
    }
    fn card(&self, title: &str) -> Div {
        div()
            .v_flex()
            .gap_4()
            .p(px(16.))
            .bg(self.surface(if self.prefs.dark { 0.95 } else { 0.93 }))
            .rounded(px(15.))
            .border_1()
            .border_color(self.edge())
            .shadow(vec![BoxShadow {
                color: Hsla::from(rgb(if self.prefs.dark { 0 } else { 0x16383e }))
                    .alpha(if self.prefs.dark { 0.14 } else { 0.065 }),
                offset: point(px(0.), px(4.)),
                blur_radius: px(16.),
                spread_radius: px(0.),
            }])
            .when(!title.is_empty(), |d| {
                d.child(
                    div()
                        .pb_3()
                        .border_b_1()
                        .border_color(self.line())
                        .text_size(px(18. * self.prefs.scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(self.prefs.accent()))
                        .child(self.text(title)),
                )
            })
    }
    fn note(&self, text: impl Into<SharedString>) -> Div {
        let text: SharedString = text.into();
        let text = self.text(text.as_ref());
        div()
            .text_size(px(12. * self.prefs.scale))
            .text_color(rgb(if self.prefs.dark { 0xadc5cb } else { 0x536d73 }))
            .child(text)
    }
    fn md(
        &self,
        id: impl Into<ElementId>,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.markdown(id, text, false, window, cx)
    }
    fn note_panel(
        &self,
        id: impl Into<ElementId>,
        title: &str,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = if text.trim_start().starts_with('#') {
            text
        } else {
            format!("## {}\n\n{text}", self.text(title))
        };
        div()
            .px(px(14.))
            .py(px(12.))
            .bg(self
                .soft_accent()
                .alpha(if self.prefs.dark { 0.14 } else { 0.075 }))
            .border_1()
            .border_color(Hsla::from(rgb(self.prefs.accent())).alpha(0.16))
            .rounded(px(12.))
            .child(self.markdown(id, text, true, window, cx))
            .into_any_element()
    }
    fn markdown(
        &self,
        id: impl Into<ElementId>,
        text: String,
        reading: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = id.into();
        let text_view = TextView::markdown(id.clone(), text, window, cx)
            .selectable(true)
            .style(
                gpui_component::text::TextViewStyle {
                    heading_base_font_size: px(15. * self.prefs.scale),
                    ..Default::default()
                }
                .heading_font_size(move |level, base| {
                    if reading {
                        base * 0.8
                    } else {
                        base * match level {
                            1 => 1.2,
                            2 => 1.0,
                            _ => 0.8,
                        }
                    }
                })
                .paragraph_gap(rems(0.65))
                .dictionary_pos_font(if cfg!(target_os = "linux") {
                    "Noto Serif"
                } else {
                    "Times New Roman"
                }),
            );
        let selection_view = text_view.clone();
        let lookup = cx.weak_entity();
        let add = lookup.clone();
        let labels = [
            self.text("查询选中文字"),
            self.text("加入生词本"),
            self.text("复制"),
        ];
        div()
            .debug_selector(|| format!("markdown-{id}"))
            .text_size(px(15. * self.prefs.scale))
            .child(text_view)
            .context_menu_with_id((id, "context-menu"), move |menu, window, cx| {
                let Some(raw) = selection_view
                    .selected_text(cx)
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| selection_view.word_at_position(window.mouse_position(), cx))
                else {
                    return menu;
                };
                let selected = raw
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .trim_matches(|c: char| {
                        c.is_ascii_punctuation()
                            || c.is_whitespace()
                            || "“”‘’，。！？；：（）".contains(c)
                    })
                    .to_owned();
                let valid = !selected.is_empty() && selected.chars().count() <= 120;
                let word = selected.clone();
                let view = lookup.clone();
                let add_word = selected.clone();
                let add_view = add.clone();
                menu.item(
                    PopupMenuItem::new(labels[0].clone())
                        .disabled(!valid)
                        .on_click(move |_, window, cx| {
                            let _ = view.update(cx, |this, cx| {
                                this.lookup_selection(word.clone(), window, cx);
                            });
                        }),
                )
                .item(
                    PopupMenuItem::new(labels[1].clone())
                        .disabled(!valid)
                        .on_click(move |_, _, cx| {
                            let _ = add_view.update(cx, |this, cx| {
                                if this.file_changes_book {
                                    return;
                                }
                                this.selected_word = add_word.clone();
                                this.send(
                                    "selected-lookup",
                                    "lookup_local",
                                    json!({"query":add_word}),
                                    Duration::ZERO,
                                    cx,
                                );
                            });
                        }),
                )
                .item(
                    PopupMenuItem::new(labels[2].clone()).on_click(move |_, _, cx| {
                        // Markdown appends newlines for the paragraph and document nodes.
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            raw.trim_end_matches('\n').to_owned(),
                        ))
                    }),
                )
            })
            .into_any_element()
    }
    fn home_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let compact = f32::from(window.bounds().size.height) < 560.;
        let height = if compact { 136. } else { 206. };
        let width = f32::from(window.bounds().size.width);
        let sphere = (width * 0.2).clamp(104., 150.);
        let mut panel = div()
            .relative()
            .h(px(height))
            .flex_shrink_0()
            .rounded(px(17.))
            .overflow_hidden()
            .border_1()
            .border_color(self.surface(0.82))
            .child(
                img(ImageSource::Resource(Resource::Embedded(
                    if self.prefs.dark {
                        "bloom-welcome-dark.svg"
                    } else {
                        "bloom-welcome-light.svg"
                    }
                    .into(),
                )))
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .object_fit(ObjectFit::Fill),
            )
            .child(
                img(ImageSource::Resource(Resource::Embedded(
                    "bloom-orb.png".into(),
                )))
                .absolute()
                .right(px(32. - sphere * 0.2))
                .top(px((height - sphere * 1.4) / 2.))
                .size(px(sphere * 1.4)),
            )
            .child(
                div()
                    .relative()
                    .v_flex()
                    .justify_center()
                    .h_full()
                    .px(px(28.))
                    .max_w(relative(0.72))
                    .gap(px(if compact { 8. } else { 12. }))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(self.prefs.accent()))
                            .child("A  W O R L D  I N  A  W O R D"),
                    )
                    .child(
                        div()
                            .text_size(px(
                                (width * 0.046).clamp(24., 32.) * self.prefs.scale.min(1.2)
                            ))
                            .font_weight(FontWeight::BOLD)
                            .child(self.text("词语之间，自有联结。")),
                    )
                    .child(self.note("从一个词开始")),
            );
        panel = panel.debug_selector(|| "home-welcome".into());
        div()
            .v_flex()
            .gap(px(14.))
            .child(panel)
            .child(
                div().h_flex().gap(px(10.)).children(
                    [
                        ("生词本", "收藏每一次发现", 2, "icons/book-open.svg"),
                        ("AI翻译", "理解不止于单词", 1, "icons/languages.svg"),
                        ("背单词", "让新词成为熟悉", 4, "icons/graduation-cap.svg"),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (title, caption, page, icon))| {
                        div()
                            .id(("home-shortcut", i))
                            .debug_selector(move || format!("home-shortcut-{i}"))
                            .h_flex()
                            .items_start()
                            .flex_1()
                            .min_w_0()
                            .gap(px(12.))
                            .px(px(14.))
                            .py(px(if compact { 10. } else { 18. }))
                            .bg(self.surface(if self.prefs.dark { 0.8 } else { 0.69 }))
                            .border_1()
                            .border_color(self.surface(0.8))
                            .rounded(px(14.))
                            .cursor_pointer()
                            .hover(|s| {
                                s.bg(self.surface(0.93))
                                    .border_color(Hsla::from(rgb(self.prefs.accent())).alpha(0.24))
                            })
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .size(px(30.))
                                    .rounded(px(9.))
                                    .bg(self.soft_accent())
                                    .h_flex()
                                    .justify_center()
                                    .child(
                                        Icon::default()
                                            .path(icon)
                                            .size(px(15.))
                                            .text_color(rgb(self.prefs.accent())),
                                    ),
                            )
                            .child(
                                div()
                                    .v_flex()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(self.text(title)),
                                    )
                                    .child(self.note(caption)),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.navigate(page, window, cx)
                            }))
                    }),
                ),
            )
            .into_any_element()
    }
    fn pronunciation_pill(
        &self,
        index: usize,
        word: &str,
        label: &str,
        phonetic: &str,
        audio: &str,
        cx: &mut Context<Self>,
    ) -> Button {
        let word = word.to_owned();
        let audio = audio.to_owned();
        let language = if index == 0 { "en-GB" } else { "en-US" };
        Button::new(("phonetic", index))
            .xsmall()
            .ghost()
            .p_0()
            .h(px(28.))
            .rounded(px(8.))
            .bg(self.soft_accent())
            .border_1()
            .border_color(self.edge())
            .child(
                div()
                    .h_flex()
                    .gap_0()
                    .text_size(px(12. * self.prefs.scale))
                    .child(
                        div()
                            .h(px(26.))
                            .px_2()
                            .h_flex()
                            .bg(self.soft_accent())
                            .text_color(rgb(self.prefs.accent()))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.text(label)),
                    )
                    .child(
                        div()
                            .px_2()
                            .font_family(if cfg!(target_os = "macos") {
                                "SF Mono"
                            } else if cfg!(target_os = "windows") {
                                "Consolas"
                            } else {
                                "Noto Sans Mono"
                            })
                            .text_color(rgb(if self.prefs.dark { 0xc8e1e2 } else { 0x36565b }))
                            .child(phonetic.trim_matches('/').to_owned()),
                    )
                    .child(
                        div()
                            .h(px(26.))
                            .px_2()
                            .h_flex()
                            .border_l_1()
                            .border_color(self.edge())
                            .child(
                                Icon::default()
                                    .path("icons/volume.svg")
                                    .size(px(14.))
                                    .text_color(rgb(self.prefs.accent())),
                            ),
                    ),
            )
            .on_click(
                cx.listener(move |this, _, _, cx| this.pronounce(&word, language, &audio, cx)),
            )
    }
    fn sense_block(
        &self,
        label: String,
        definitions: Vec<String>,
        key: String,
        collapsible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let expanded = self.expanded_content.contains(&key);
        let count = if collapsible && !expanded {
            5
        } else {
            definitions.len()
        };
        let mut block = div().v_flex().gap(px(12.)).child(
            div()
                .h_flex()
                .gap(px(12.))
                .child(self.pos(self.text(&label)))
                .child(div().flex_1().h(px(1.)).bg(self.line())),
        );
        for (i, definition) in definitions.iter().take(count).enumerate() {
            block = block.child(
                div()
                    .h_flex()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        self.note(format!("{:02}", i + 1))
                            .w(px(20.))
                            .flex_shrink_0(),
                    )
                    .child(div().flex_1().min_w_0().child(self.md(
                        SharedString::from(format!("{key}-{i}")),
                        definition.clone(),
                        window,
                        cx,
                    ))),
            );
        }
        if collapsible && definitions.len() > 5 {
            block = block.child(
                Button::new(SharedString::from(format!("toggle-{key}")))
                    .ghost()
                    .xsmall()
                    .label(self.text(if expanded { "收起" } else { "展开更多" }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.expanded_content.remove(&key) {
                            this.expanded_content.insert(key.clone());
                        }
                        cx.notify();
                    })),
            );
        }
        block
    }
    fn query_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let sources = self.prefs.source_order.clone();
        let suggestions_visible = self.prefs.suggestions && !self.suggestions.is_empty();
        let ring_color = self.soft_accent();
        // Reserve the 60px search field and a 4px halo gutter at both ends.
        let popup_height =
            (self.page_scroll.bounds().size.height - px(68.) - self.page_scroll.offset().y)
                .clamp(px(34.), px(340.));
        let suggestion_extent =
            60. + (self.suggestions.len().min(10) as f32 * 34. + 1.).min(f32::from(popup_height));
        let mut content = div()
            .v_flex()
            // Keep the halo inside the viewport at the top of an unscrolled page.
            .pt(px(4.))
            .gap(px(12.))
            .child(
                div()
                    .relative()
                    .debug_selector(|| "query-search".into())
                    .v_flex()
                    .rounded(px(14.))
                    .when(suggestions_visible, |d| d.rounded_b(px(0.)))
                    .border_1()
                    .border_color(Hsla::from(rgb(self.prefs.accent())).alpha(0.55))
                    .bg(self.surface(if self.prefs.dark { 0.95 } else { 0.93 }))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .p(px(7.))
                            .gap_1()
                            .h(px(58.))
                            .child(
                                Icon::default()
                                    .path("icons/search.svg")
                                    .size(px(22.))
                                    .text_color(rgb(self.prefs.accent())),
                            )
                            .child(div().flex_1().child(
                                Input::new(&self.input).appearance(false).text_size(px(
                                    (if self.input.read(cx).value().is_empty() {
                                        15.
                                    } else {
                                        18.
                                    }) * self.prefs.scale,
                                )),
                            ))
                            .child(
                                Button::new("search")
                                    .label(self.text("查询"))
                                    .primary()
                                    .h(px(40.))
                                    .min_w(px(76.))
                                    .rounded(px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .bg(self.primary_background())
                                    .text_color(rgb(if self.prefs.dark {
                                        0x10343b
                                    } else {
                                        0xffffff
                                    }))
                                    .disabled(self.lookup_pending())
                                    .on_click(cx.listener(|this, _, _, cx| this.lookup(cx))),
                            ),
                    )
                    .when(
                        suggestions_visible
                            || self.input.read(cx).focus_handle(cx).is_focused(window),
                        |d| {
                            d.child(
                                deferred(scroll_overlay(
                                    &self.page_scroll,
                                    canvas(
                                        |_, _, _| (),
                                        move |bounds, _, window, _| {
                                            // One continuous focus ring encloses search and suggestions.
                                            let mut ring = outline(
                                                bounds.dilate(px(3.)),
                                                ring_color,
                                                BorderStyle::default(),
                                            );
                                            ring.corner_radii = Corners::all(px(17.));
                                            ring.border_widths = Edges::all(px(3.));
                                            window.paint_quad(ring);
                                        },
                                    )
                                    .absolute()
                                    .top(px(-1.))
                                    .left(px(-1.))
                                    .right(px(-1.))
                                    .h(px(
                                        if suggestions_visible {
                                            suggestion_extent
                                        } else {
                                            60.
                                        },
                                    )),
                                ))
                                .with_priority(0),
                            )
                        },
                    )
                    .when(suggestions_visible, |d| {
                        d.child(
                            deferred(scroll_overlay(
                                &self.page_scroll,
                                div()
                                    .id("suggestion-popup")
                                    .occlude()
                                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                        this.dismiss_suggestions();
                                        cx.notify();
                                    }))
                                    .debug_selector(|| "suggestion-popup".into())
                                    .absolute()
                                    .top_full()
                                    // Absolute offsets are measured inside the search border.
                                    // Extend both edges by its 1px width to share the outer bounds.
                                    .left(px(-1.))
                                    .right(px(-1.))
                                    .v_flex()
                                    .max_h(popup_height)
                                    .overflow_y_scroll()
                                    .bg(self.surface(0.98))
                                    .rounded_b(px(14.))
                                    .border_1()
                                    .border_t_0()
                                    .border_color(Hsla::from(rgb(self.prefs.accent())).alpha(0.55))
                                    .children(self.suggestions.iter().take(10).enumerate().map(
                                        |(i, s)| {
                                            let word = s.clone();
                                            div()
                                                .id(("suggest", i))
                                                .debug_selector(move || {
                                                    format!("suggestion-row-{i}")
                                                })
                                                .h_flex()
                                                .h(px(34.))
                                                .flex_shrink_0()
                                                .px(px(16.))
                                                .cursor_pointer()
                                                .text_size(px(15. * self.prefs.scale))
                                                .font_weight(FontWeight::MEDIUM)
                                                .when(self.suggestion_index == Some(i), |d| {
                                                    d.bg(self.soft_accent())
                                                })
                                                .hover(|s| s.bg(self.soft_accent()))
                                                .child(word.clone())
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.input.update(cx, |s, cx| {
                                                            s.set_value(word.clone(), window, cx)
                                                        });
                                                        this.lookup(cx);
                                                    },
                                                ))
                                                .into_any_element()
                                        },
                                    )),
                            ))
                            .with_priority(0),
                        )
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .gap_1()
                    .p_1()
                    .h(px(48.))
                    .rounded(px(12.))
                    .bg(self.surface(0.28))
                    .children(
                        sources
                            .into_iter()
                            .filter(|i| self.prefs.enabled_sources.contains(i))
                            .map(|i| {
                                Button::new(("source", i))
                                    .xsmall()
                                    .child(
                                        div()
                                            .text_size(px(14. * self.prefs.scale))
                                            .line_height(relative(1.))
                                            .child(self.text(SOURCE_NAMES[i])),
                                    )
                                    .flex_1()
                                    .h(px(38.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .ghost()
                                    .text_color(rgb(if self.prefs.dark {
                                        0xc8e1e2
                                    } else {
                                        0x36565b
                                    }))
                                    .when(i == self.nav.source, |b| {
                                        b.selected(true)
                                            .bg(self.surface(if self.prefs.dark {
                                                0.95
                                            } else {
                                                0.93
                                            }))
                                            .text_color(rgb(self.prefs.accent()))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.select_source(i, cx);
                                    }))
                                    .into_any_element()
                            }),
                    ),
            );
        if self.lookup_pending() {
            content = content.child(
                self.note(if self.nav.source == 0 && !self.dictionary_ready {
                    "正在初始化离线词库，首次使用需要片刻…"
                } else {
                    "正在查询…"
                }),
            );
        }
        if !self.nav.result.is_null() {
            let result = self.nav.result.clone();
            let entries = result["entries"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![result.clone()]);
            if result["entries"].as_array().is_some_and(|a| a.is_empty()) {
                content = content.child(
                    self.card("")
                        .child(self.note(self.format_text("没有找到“{0}”", &[&self.nav.query])))
                        .children(
                            result["suggestions"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .enumerate()
                                .filter_map(|(i, v)| {
                                    v.as_str().map(|s| {
                                        let word = s.to_owned();
                                        Button::new(("correction", i))
                                            .label(word.clone())
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.input.update(cx, |s, cx| {
                                                    s.set_value(word.clone(), window, cx)
                                                });
                                                this.lookup(cx);
                                            }))
                                            .into_any_element()
                                    })
                                }),
                        ),
                );
            } else {
                for (entry_index, entry) in entries.into_iter().enumerate() {
                    let word = entry["word"].as_str().unwrap_or(&self.nav.query).to_owned();
                    let mut item_result = result.clone();
                    if result["entries"].is_array() {
                        item_result["entries"] = json!([entry.clone()]);
                    }
                    let saved = self
                        .book
                        .iter()
                        .any(|e| string(e, "word").eq_ignore_ascii_case(&word));
                    let mut heading = div()
                        .h_flex()
                        .flex_wrap()
                        .gap(px(12.))
                        .items_center()
                        .child(
                            div()
                                .text_size(px(32. * self.prefs.scale))
                                .font_weight(FontWeight::BOLD)
                                .child(word.clone()),
                        );
                    if !result["content"].is_string() {
                        let phonetics = [
                            (
                                "英",
                                entry["ukPhonetic"]
                                    .as_str()
                                    .or_else(|| entry["phonetic"].as_str())
                                    .or_else(|| entry["pronunciation"].as_str())
                                    .unwrap_or(""),
                            ),
                            (
                                "美",
                                entry["usPhonetic"]
                                    .as_str()
                                    .or_else(|| entry["phonetic"].as_str())
                                    .or_else(|| entry["pronunciation"].as_str())
                                    .unwrap_or(""),
                            ),
                        ];
                        heading = heading.child(
                            div().h_flex().flex_wrap().gap_2().children(
                                phonetics
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, (label, phonetic))| {
                                        self.pronunciation_pill(
                                            i,
                                            &word,
                                            label,
                                            phonetic,
                                            &string(
                                                &entry,
                                                if i == 0 { "ukAudio" } else { "usAudio" },
                                            ),
                                            cx,
                                        )
                                    }),
                            ),
                        );
                    }
                    let mut left = div()
                        .v_flex()
                        .gap(px(12.))
                        .flex_1()
                        .min_w_0()
                        .child(heading);
                    if result["modelName"].is_string() {
                        left = left.child(self.note(string(&result, "modelName")));
                    }
                    let forms: Vec<_> = string(&entry, "exchange")
                        .split('/')
                        .filter_map(|part| {
                            part.split_once(':')
                                .map(|(code, value)| (code.to_owned(), value.to_owned()))
                        })
                        .collect();
                    if !forms.is_empty() {
                        left = left.child(
                            div()
                                .h_flex()
                                .flex_wrap()
                                .gap_2()
                                .child(self.note("词形变化："))
                                .children(forms.into_iter().map(|(code, value)| {
                                    div()
                                        .h_flex()
                                        .gap_1()
                                        .px_2()
                                        .py_1()
                                        .rounded(px(7.))
                                        .border_1()
                                        .border_color(self.edge())
                                        .text_size(px(12. * self.prefs.scale))
                                        .child(
                                            div()
                                                .text_color(rgb(self.prefs.accent()))
                                                .child(format!("[{code}]")),
                                        )
                                        .child(value)
                                })),
                        );
                    }
                    let mut card = self.card("").gap(px(14.)).child(
                        div()
                            .h_flex()
                            .items_start()
                            .justify_between()
                            .gap(px(12.))
                            .child(left)
                            .child(
                                Button::new("bookmark")
                                    .xsmall()
                                    .h(px(32.))
                                    .flex_shrink_0()
                                    .label(self.text(if saved {
                                        "已加入生词本"
                                    } else {
                                        "加入生词本"
                                    }))
                                    .icon(Icon::default().path("icons/book-open.svg").size(px(12.)))
                                    .bg(self.soft_accent())
                                    .text_color(rgb(self.prefs.accent()))
                                    .border_1()
                                    .border_color(self.edge())
                                    .disabled(saved || self.pending.contains("add"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.add_lookup_result(item_result.clone(), cx)
                                    })),
                            ),
                    );
                    card = card.child(div().border_t_1().border_color(self.line()).h(px(1.)));
                    if result["content"].is_string() {
                        card = card.child(self.md(
                            "ai-answer",
                            string(&result, "content"),
                            window,
                            cx,
                        ));
                    } else if result["senses"].is_array() {
                        if let Some(sections) = result["sections"].as_array() {
                            if sections.len() > 1 {
                                card = card.child(
                                    ButtonGroup::new("definition-sections").pt_2().children(
                                        sections.iter().enumerate().map(|(i, s)| {
                                            self.choice_button(("section", i), self.section == i)
                                                .label(self.text(if s["id"] == "collins" {
                                                    "柯林斯"
                                                } else {
                                                    "简明"
                                                }))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.section = i;
                                                    cx.notify();
                                                }))
                                        }),
                                    ),
                                );
                            }
                        }
                        let selected = result["sections"]
                            .as_array()
                            .and_then(|a| a.get(self.section))
                            .unwrap_or(&result);
                        for (sense_index, sense) in selected["senses"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .enumerate()
                        {
                            let definitions = sense["definitions"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|d| d.as_str().map(str::to_owned))
                                .collect();
                            card = card.child(self.sense_block(
                                string(sense, "partOfSpeech"),
                                definitions,
                                format!("{}-{}-sense-{sense_index}", self.nav.query, self.section),
                                result["sections"].as_array().is_some_and(|a| !a.is_empty()),
                                window,
                                cx,
                            ));
                        }
                        for (field, limit) in [("examples", 3), ("phrases", 4)] {
                            let Some(items) = selected[field].as_array().filter(|a| !a.is_empty())
                            else {
                                continue;
                            };
                            let key = format!("{}-{}-{field}", self.nav.query, self.section);
                            let expanded = self.expanded_content.contains(&key);
                            let visible: Vec<_> = items
                                .iter()
                                .take(if expanded { items.len() } else { limit })
                                .cloned()
                                .collect();
                            let mut extra = json!({});
                            extra[field] = json!(visible);
                            card = card.child(self.md(
                                SharedString::from(format!("online-{field}")),
                                online_markdown(&extra, 0),
                                window,
                                cx,
                            ));
                            if items.len() > limit {
                                card = card.child(
                                    Button::new(SharedString::from(key.clone()))
                                        .label(self.text(if expanded {
                                            "收起"
                                        } else {
                                            "展开全部"
                                        }))
                                        .xsmall()
                                        .ghost()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.expanded_content.remove(&key) {
                                                this.expanded_content.insert(key.clone());
                                            }
                                            cx.notify();
                                        })),
                                );
                            }
                        }
                        let url = string(&result, "sourceUrl");
                        if !url.is_empty() {
                            card = card.child(
                                Button::new("source-link")
                                    .label(self.text("查看来源"))
                                    .ghost()
                                    .on_click(move |_, _, cx| cx.open_url(&url)),
                            );
                        }
                    } else {
                        for (i, (pos, definitions)) in aurora_gpui::model::local_senses(&entry)
                            .into_iter()
                            .enumerate()
                        {
                            card = card.child(self.sense_block(
                                pos,
                                definitions,
                                format!("local-{}-{entry_index}-{i}", self.nav.query),
                                false,
                                window,
                                cx,
                            ));
                        }
                        let definition = string(&entry, "definition");
                        if !definition.is_empty() && definition != string(&entry, "translation") {
                            card = card.child(div().v_flex().gap_2().child(self.note("EN")).child(
                                self.md(
                                    SharedString::from(format!("local-definition-{entry_index}")),
                                    definition,
                                    window,
                                    cx,
                                ),
                            ));
                        }
                    }
                    if let Some(p) = result.get("performance") {
                        card = card.child(self.note(self.format_text(
                            "首字 {0} ms · 总耗时 {1} ms · {2} token/s",
                            &[
                                &p["firstTokenMs"].to_string(),
                                &p["totalMs"].to_string(),
                                &format!("{:.1}", p["tokensPerSecond"].as_f64().unwrap_or(0.)),
                            ],
                        )));
                    }
                    let note = string(&result, "note");
                    if !note.is_empty() {
                        card = card.child(self.note(note));
                    }
                    content = content.child(card.id(("lookup-entry", entry_index)));
                }
            }
        } else if !self.lookup_pending() {
            content = content.child(self.home_view(window, cx));
        }
        if self.graph_open {
            content = content.child(self.graph_view(window, cx));
        }
        content.into_any_element()
    }
    fn pos(&self, label: String) -> Div {
        div()
            .font_family(if cfg!(target_os = "linux") {
                "Noto Serif"
            } else {
                "Times New Roman"
            })
            .font_weight(FontWeight::BOLD)
            .italic()
            .text_color(rgb(self.prefs.accent()))
            .child(label)
    }
    pub(super) fn model_ready(&self) -> bool {
        self.llm["engineAvailable"].as_bool().unwrap_or(false)
            && self.llm["models"].as_array().is_some_and(|a| {
                a.iter()
                    .any(|m| m["modelId"] == MODELS[self.prefs.model] && m["installed"] == true)
            })
    }
    fn graph_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let graph = self.graph.clone();
        let mut card = self.card("单词记忆图谱");
        if self.pending.contains("graph") {
            return card
                .child(self.note("正在查询词根词缀与近义关系…"))
                .into_any_element();
        }
        if graph.is_null() {
            return card
                .child(self.note("图谱查询未完成。"))
                .child(
                    Button::new("graph-retry")
                        .label(self.text("重试"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.send(
                                "graph",
                                "lookup_word_graph",
                                json!({"query":this.nav.query}),
                                Duration::ZERO,
                                cx,
                            )
                        })),
                )
                .into_any_element();
        }
        let morphology = graph["morphology"].as_array().cloned().unwrap_or_default();
        let senses = graph["senses"].as_array().cloned().unwrap_or_default();
        let spelling = graph["spelling"].as_array().cloned().unwrap_or_default();
        let has_evidence = !morphology.is_empty() || !senses.is_empty();
        card = card.child(
            div().flex().justify_center().child(
                div()
                    .px(px(14.))
                    .py(px(6.))
                    .rounded(px(10.))
                    .bg(self.primary_background())
                    .text_color(rgb(if self.prefs.dark { 0x10343b } else { 0xffffff }))
                    .text_size(px(18. * self.prefs.scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(string(&graph, "word")),
            ),
        );
        if !has_evidence && spelling.is_empty() {
            card = card.child(self.note("暂未找到有可靠来源的词汇关系。"));
        } else {
            let connectors = canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let x = f32::from(bounds.origin.x);
                    let y = f32::from(bounds.origin.y);
                    let w = f32::from(bounds.size.width);
                    let mut path = PathBuilder::stroke(px(1.));
                    path.move_to(point(px(x + w / 2.), px(y)));
                    path.line_to(point(px(x + w / 2.), px(y + 12.)));
                    path.move_to(point(px(x + w / 6.), px(y + 12.)));
                    path.line_to(point(px(x + w * 5. / 6.), px(y + 12.)));
                    for fraction in [1. / 6., 0.5, 5. / 6.] {
                        path.move_to(point(px(x + w * fraction), px(y + 12.)));
                        path.line_to(point(px(x + w * fraction), px(y + 28.)));
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, rgb(0x8eb9b7));
                    }
                },
            )
            .h(px(28.))
            .w_full();
            let stacked = f32::from(window.bounds().size.width) <= 620.;
            if !stacked {
                card = card.child(connectors);
            }
            let branch = |title: &str| {
                div()
                    .v_flex()
                    .when(stacked, |d| d.w_full())
                    .when(!stacked, |d| d.flex_1())
                    .min_w_0()
                    .p_3()
                    .gap_3()
                    .bg(self.surface(0.65))
                    .border_1()
                    .border_color(self.line())
                    .rounded(px(10.))
                    .child(self.note(title.to_owned()))
            };
            let mut roots = branch("词根词缀");
            for (i, part) in morphology.iter().enumerate() {
                let mut row = div().h_flex().flex_wrap().gap_1();
                for (j, component) in part["components"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .enumerate()
                {
                    let word = component.to_owned();
                    let eligible = word.len() >= 2
                        && word.len() <= 40
                        && word.bytes().all(|b| b.is_ascii_alphabetic());
                    row = if eligible {
                        row.child(
                            Button::new(SharedString::from(format!("morpheme-{i}-{j}")))
                                .label(word.clone())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.follow(word.clone(), window, cx)
                                })),
                        )
                    } else {
                        row.child(
                            div()
                                .py_1()
                                .text_color(rgb(self.prefs.accent()))
                                .child(word),
                        )
                    };
                }
                let url = string(part, "sourceUrl");
                roots = roots.child(row).when(url.starts_with("https://"), |d| {
                    d.child(
                        Button::new(("morpheme-source", i))
                            .label(self.text("来源 ↗"))
                            .ghost()
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                    )
                });
            }
            if morphology.is_empty() {
                roots = roots.child(self.note("—"));
            }
            let mut meanings = branch("意思相近");
            for (i, sense) in senses.iter().enumerate() {
                meanings = meanings
                    .child(self.pos(string(sense, "partOfSpeech")))
                    .child(
                        div()
                            .text_size(px(15. * self.prefs.scale))
                            .child(string(sense, "gloss")),
                    )
                    .child(
                        div().h_flex().flex_wrap().gap_1().children(
                            sense["synonyms"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .enumerate()
                                .map(|(j, node)| {
                                    let word = string(node, "word");
                                    Button::new(SharedString::from(format!("synonym-{i}-{j}")))
                                        .debug_selector(move || format!("graph-synonym-{i}-{j}"))
                                        .label(word.clone())
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.follow(word.clone(), window, cx)
                                        }))
                                        .into_any_element()
                                }),
                        ),
                    );
                if let Some(first) = sense["synonyms"].as_array().and_then(|a| a.first()) {
                    let url = string(first, "sourceUrl");
                    if url.starts_with("https://") {
                        meanings = meanings.child(
                            Button::new(("sense-source", i))
                                .label(self.text("来源 ↗"))
                                .ghost()
                                .on_click(move |_, _, cx| cx.open_url(&url)),
                        );
                    }
                }
            }
            if senses.is_empty() {
                meanings = meanings.child(self.note("—"));
            }
            let mut similar = branch("拼写相近");
            similar = similar.child(div().h_flex().flex_wrap().gap_1().children(
                spelling.iter().enumerate().map(|(i, node)| {
                    let word = string(node, "word");
                    Button::new(("spelling", i))
                        .label(word.clone())
                        .tooltip(string(node, "detail"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.follow(word.clone(), window, cx)
                        }))
                        .into_any_element()
                }),
            ));
            if spelling.is_empty() {
                similar = similar.child(self.note("—"));
            }
            card = card.child(
                div()
                    .flex()
                    .when(stacked, |d| d.flex_col())
                    .items_start()
                    .gap(px(11.))
                    .child(roots)
                    .child(meanings)
                    .child(similar),
            );
        }
        for warning in graph["warnings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            card = card.child(self.note(warning.to_owned()));
        }
        card = card.child(
            div()
                .h_flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("wordnet-attribution")
                        .label("Open English WordNet")
                        .ghost()
                        .on_click(|_, _, cx| cx.open_url("https://en-word.net/")),
                )
                .child(
                    Button::new("wiktionary-attribution")
                        .label("Kaikki / Wiktionary")
                        .ghost()
                        .on_click(|_, _, cx| cx.open_url("https://kaikki.org/dictionary/English/")),
                ),
        );
        if has_evidence && self.model_ready() {
            let evidence = morphology
                .iter()
                .map(|m| format!("构词：{}", string(m, "label")))
                .chain(senses.iter().map(|s| {
                    format!(
                        "义项 {} ({})：{}",
                        string(s, "id"),
                        string(s, "gloss"),
                        s["synonyms"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|w| string(w, "word"))
                            .collect::<Vec<_>>()
                            .join("、")
                    )
                }))
                .collect::<Vec<_>>()
                .join("\n");
            card=card.child(Button::new("mnemonic").label(self.text("AI 记忆提示")).disabled(self.pending.contains("mnemonic")).on_click(cx.listener(move|this,_,_,cx|this.send("mnemonic","generate_graph_mnemonic",json!({"word":this.nav.query,"evidence":evidence,"modelId":MODELS[this.prefs.model]}),Duration::ZERO,cx))));
        }
        if !self.mnemonic.is_null() {
            card = card
                .child(
                    self.md(
                        "mnemonic-answer",
                        self.mnemonic
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| string(&self.mnemonic, "content")),
                        window,
                        cx,
                    ),
                )
                .child(self.note("AI 提示仅用于辅助记忆，词汇关系以所列来源为准。"));
        }
        card.into_any_element()
    }
    fn translation_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let identity = div()
            .h_flex()
            .gap(px(14.))
            .items_start()
            .child(
                div()
                    .size(px(48.))
                    .rounded(px(15.))
                    .bg(self.soft_accent())
                    .h_flex()
                    .justify_center()
                    .child(
                        Icon::default()
                            .path("icons/languages.svg")
                            .size(px(24.))
                            .text_color(rgb(self.prefs.accent())),
                    ),
            )
            .child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(self.prefs.accent()))
                            .child("L O C A L  L L M"),
                    )
                    .child(
                        div()
                            .text_size(px(22. * self.prefs.scale))
                            .font_weight(FontWeight::BOLD)
                            .child(self.text("本地 AI 翻译")),
                    )
                    .child(self.note("使用当前选择的本地模型，在设备上完成中英翻译。")),
            );
        let mut content=div().v_flex().gap_4().child(identity).child(self.card("").debug_selector(||"translation-card".into()).child(Input::new(&self.translation_input).h(px(176.)).bg(self.soft_accent().alpha(0.045))).child(div().h_flex().justify_between().items_center().child(self.note(MODELS[self.prefs.model])).child(Button::new("translate").h(px(40.)).label(self.text("翻译")).primary().disabled(self.pending.contains("translation")).on_click(cx.listener(|this,_,_,cx|{let text=this.translation_input.read(cx).value().to_string();if text.trim().is_empty(){return;}let id=this.serial+1;this.translation=Value::Null;this.send("translation","translate_llm",json!({"text":text,"modelId":MODELS[this.prefs.model],"systemPrompt":this.prefs.translation_prompt,"requestId":format!("translation-{id}")}),Duration::ZERO,cx);})))));
        let text = string(&self.translation, "translation");
        content = content.child(
            self.card("译文")
                .min_h(px(200.))
                .border_l_3()
                .border_color(rgb(self.prefs.accent()))
                .when(text.is_empty(), |d| {
                    d.child(self.note(if self.pending.contains("translation") {
                        "正在翻译…"
                    } else {
                        "输入文本后，即可获得翻译。"
                    }))
                })
                .when(!text.is_empty(), |d| {
                    d.child(self.md("translation-result", text.clone(), window, cx))
                })
                .when(!text.is_empty(), |d| {
                    d.child(
                        Button::new("copy-translation")
                            .label(self.text("复制译文"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                            }),
                    )
                }),
        );
        if let Some(p) = self.translation.get("performance") {
            content = content.child(self.note(self.format_text(
                "首字 {0} ms · 总耗时 {1} ms · {2} token/s",
                &[
                    &p["firstTokenMs"].to_string(),
                    &p["totalMs"].to_string(),
                    &format!("{:.1}", p["tokensPerSecond"].as_f64().unwrap_or(0.)),
                ],
            )));
        }
        let note = string(&self.translation, "note");
        if !note.is_empty() {
            content = content.child(self.note(note));
        }
        content.into_any_element()
    }
    fn vocabulary_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.book_detail_open || self.editing {
            return div()
                .v_flex()
                .w_full()
                .child(self.book_detail(window, cx))
                .into_any_element();
        }
        let mut page = div().v_flex().gap_4().child(
            div()
                .h_flex()
                .p(px(6.))
                .rounded(px(13.))
                .border_1()
                .border_color(self.edge())
                .bg(linear_gradient(
                    105.,
                    linear_color_stop(self.surface(0.69), 0.),
                    linear_color_stop(Hsla::from(rgb(0x77ccb3)).alpha(0.18), 1.),
                ))
                .gap_2()
                .items_center()
                .child(div().flex_1().child(Input::new(&self.book_search)))
                .child(Button::new("new-entry").size(px(40.)).label("＋").on_click(
                    cx.listener(|this, _, window, cx| this.edit(Value::Null, window, cx)),
                ))
                .child(self.note(self.format_text("{0} 个生词", &[&self.book.len().to_string()])))
                .child(
                    Button::new("book-tools")
                        .ghost()
                        .size(px(32.))
                        .label("•••")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.book_tools = !this.book_tools;
                            cx.notify();
                        })),
                ),
        );
        if self.book_tools {
            page = page.child(self.file_buttons(cx));
        }
        let weak = cx.weak_entity();
        let edit_label = self.text("编辑");
        let delete_label = self.text("删除");
        let book_generation = self.book_generation;
        let search = self.book_search.read(cx).value().to_lowercase();
        let filtered: Vec<_> = self
            .book
            .iter()
            .filter(|entry| {
                format!(
                    "{} {} {} {}",
                    string(entry, "word"),
                    string(entry, "phonetic"),
                    string(entry, "definitionMarkdown"),
                    string(entry, "examplesMarkdown")
                )
                .to_lowercase()
                .contains(&search)
            })
            .cloned()
            .collect();
        let list = self
            .card("生词汇总")
            .id("vocabulary-list")
            .debug_selector(|| "vocabulary-list".into())
            .track_focus(&self.list_focus)
            .w_full()
            .min_w_0()
            .child(
                div()
                    .grid()
                    .grid_cols(
                        if f32::from(window.bounds().size.width) >= 620. && self.prefs.scale <= 1.2
                        {
                            2
                        } else {
                            1
                        },
                    )
                    .gap_3()
                    .children(filtered.iter().enumerate().map(|(i, entry)| {
                        let item = entry.clone();
                        let editing_item = item.clone();
                        let id = item["id"].as_i64();
                        let menu_id = id
                            .map(|id| ("book-menu", id as u64))
                            .unwrap_or(("book-menu-index", i as u64));
                        let view_edit = weak.clone();
                        let view_delete = weak.clone();
                        let edit_label = edit_label.clone();
                        let delete_label = delete_label.clone();
                        div()
                            .id(("book-entry", i))
                            .debug_selector(move || format!("book-entry-{i}"))
                            .min_w_0()
                            .v_flex()
                            .gap_1()
                            .px(px(9.))
                            .py(px(11.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(if self.selected == id {
                                Hsla::from(rgb(self.prefs.accent())).alpha(0.28)
                            } else {
                                self.edge().alpha(0.06)
                            })
                            .bg(if self.selected == id {
                                self.soft_accent()
                            } else {
                                self.surface(0.3)
                            })
                            .text_color(rgb(if self.prefs.dark { 0xe6f6f4 } else { 0x173e43 }))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(18. * self.prefs.scale))
                                    .child(string(entry, "word")),
                            )
                            .child(self.note(string(entry, "phonetic")))
                            .child(
                                self.note(aurora_gpui::model::note_preview(&string(
                                    entry,
                                    "definitionMarkdown",
                                )))
                                .truncate(),
                            )
                            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                if this.book_generation != book_generation {
                                    return;
                                }
                                if this.pending.contains("save")
                                    || this.file_changes_book
                                    || this.editing && this.dirty
                                {
                                    this.error = "请先保存或取消当前编辑。".into();
                                    cx.notify();
                                    return;
                                }
                                this.list_focus.focus(window);
                                this.selected = id;
                                this.book_detail_open = true;
                                this.book_opened_by_click = Some(std::time::Instant::now());
                                this.page_scroll.set_offset(point(px(0.), px(0.)));
                                this.editing = false;
                                this.delete_confirm = None;
                                if event.click_count() == 2 {
                                    this.edit(item.clone(), window, cx);
                                }
                                cx.notify();
                            }))
                            .context_menu_with_id(menu_id, move |menu, _, _| {
                                let v = view_edit.clone();
                                let item = editing_item.clone();
                                let d = view_delete.clone();
                                menu.item(PopupMenuItem::new(edit_label.clone()).on_click(
                                    move |_, window, cx| {
                                        let _ = v.update(cx, |this, cx| {
                                            if this.book_generation == book_generation {
                                                this.edit(item.clone(), window, cx);
                                            }
                                        });
                                    },
                                ))
                                .item(
                                    PopupMenuItem::new(delete_label.clone()).on_click(
                                        move |_, _, cx| {
                                            let _ = d.update(cx, |this, cx| {
                                                if this.book_generation != book_generation {
                                                    return;
                                                }
                                                if let Some(id) = id {
                                                    this.request_delete(id, cx);
                                                }
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                            })
                            .into_any_element()
                    })),
            )
            .when(filtered.is_empty(), |d| {
                d.child(self.note(if self.book.is_empty() {
                    "还没有生词，可从查询结果加入，或新建一条。"
                } else {
                    "没有匹配的生词。"
                }))
            });
        if let Some(id) = self.delete_confirm {
            page = page.child(
                self.card("确认删除")
                    .child(self.delete_confirmation(id, cx)),
            );
        }
        page = page.child(list);
        page.into_any_element()
    }
    fn book_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut card = self
            .card("单词详解")
            .id("vocabulary-detail")
            .debug_selector(|| "vocabulary-detail".into());
        let entry = self.selected_entry();
        if self.editing {
            let speech_word = self.word.read(cx).value().to_string();
            card = card.child(
                div()
                    .h_flex()
                    .gap_3()
                    .items_start()
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .child(self.note("单词"))
                            .child(Input::new(&self.word).disabled(self.file_changes_book)),
                    )
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .child(self.note("音标"))
                            .child(
                                Input::new(&self.phonetic)
                                    .disabled(self.file_changes_book)
                                    .suffix(
                                        Button::new("edit-speak")
                                            .icon(Icon::default().path("icons/volume.svg"))
                                            .ghost()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.speak(&speech_word, cx)
                                            })),
                                    ),
                            ),
                    ),
            );
            for (i, (title, input, template)) in [
                ("单词释义", self.definition.clone(), "## 释义\n\n- "),
                (
                    "例句与笔记",
                    self.examples.clone(),
                    "## 例句\n\n1. **English sentence.**\n   中文翻译。",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let value = input.read(cx).value().to_string();
                let target = input.clone();
                card = card.child(
                    div()
                        .v_flex()
                        .gap_2()
                        .child(
                            div()
                                .h_flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .h(px(42.))
                                .flex_shrink_0()
                                .gap(px(12.))
                                .child(self.text(title))
                                .child(
                                    Button::new(("template", i))
                                        .label(self.text("插入模板"))
                                        .disabled(self.file_changes_book)
                                        .ghost()
                                        .on_click(cx.listener(move |_, _, window, cx| {
                                            target.update(cx, |s, cx| {
                                                let old = s.value().to_string();
                                                let content = if old.trim().is_empty() {
                                                    template.to_owned()
                                                } else {
                                                    format!("{old}\n\n{template}")
                                                };
                                                s.set_value(content, window, cx)
                                            })
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .v_flex()
                                .rounded(px(10.))
                                .border_1()
                                .border_color(self.edge())
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .h(px(31.))
                                        .px(px(12.))
                                        .bg(self.soft_accent().alpha(0.045))
                                        .border_b_1()
                                        .border_color(self.edge())
                                        .child(self.note("Markdown 编辑")),
                                )
                                .child(
                                    Input::new(&input)
                                        .disabled(self.file_changes_book)
                                        .appearance(false)
                                        .h(px(132.)),
                                )
                                .child(
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .h(px(31.))
                                        .px(px(12.))
                                        .bg(self.soft_accent().alpha(0.045))
                                        .border_t_1()
                                        .border_b_1()
                                        .border_color(self.edge())
                                        .child(self.note("预览")),
                                )
                                .child(
                                    div()
                                        .id(("markdown-preview", i))
                                        .max_h(px(200.))
                                        .overflow_y_scroll()
                                        .p(px(13.))
                                        .child(self.markdown(
                                            ("preview", i),
                                            value,
                                            true,
                                            window,
                                            cx,
                                        )),
                                ),
                        ),
                );
            }
            card = card.child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .justify_end()
                    .child(self.note(if self.dirty {
                        "有未保存的修改"
                    } else {
                        "内容已保存"
                    }))
                    .child(
                        Button::new("cancel-edit")
                            .h(px(40.))
                            .disabled(self.pending.contains("save"))
                            .label(self.text("取消"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.editing = false;
                                this.dirty = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("save-entry")
                            .h(px(40.))
                            .label(self.text("保存生词"))
                            .primary()
                            .disabled(self.pending.contains("save"))
                            .on_click(cx.listener(|this, _, _, cx| this.save_entry(cx))),
                    ),
            );
        } else if !entry.is_null() {
            let word = string(&entry, "word");
            let speech_word = word.clone();
            let editing_entry = entry.clone();
            let phonetic = string(&entry, "phonetic");
            card = card
                .child(
                    div()
                        .text_size(px(32. * self.prefs.scale))
                        .font_weight(FontWeight::BOLD)
                        .child(word),
                )
                .child(
                    div()
                        .h_flex()
                        .gap_2()
                        .items_center()
                        .child(self.note(phonetic))
                        .child(
                            Button::new("book-speak")
                                .icon(Icon::default().path("icons/volume.svg"))
                                .ghost()
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.speak(&speech_word, cx)),
                                ),
                        ),
                )
                .child(self.note_panel(
                    "book-definition",
                    "释义",
                    string(&entry, "definitionMarkdown"),
                    window,
                    cx,
                ))
                .when(
                    !string(&entry, "examplesMarkdown").trim().is_empty(),
                    |card| {
                        card.child(self.note_panel(
                            "book-examples",
                            "例句与笔记",
                            string(&entry, "examplesMarkdown"),
                            window,
                            cx,
                        ))
                    },
                )
                .child(
                    div()
                        .h_flex()
                        .gap_2()
                        .child(
                            Button::new("edit-entry")
                                .h(px(40.))
                                .border_color(self.edge())
                                .label(self.text("编辑"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.edit(editing_entry.clone(), window, cx)
                                })),
                        )
                        .child(
                            Button::new("delete-entry")
                                .ghost()
                                .h(px(40.))
                                .text_color(rgb(0xbd5367))
                                .label(self.text("删除"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(id) = this.selected {
                                        this.request_delete(id, cx);
                                    }
                                })),
                        ),
                );
        } else {
            card = card.child(self.note("选择一个单词查看笔记。"));
        }
        if self.status == "内容已保存" {
            card = card.child(self.note("内容已保存"));
        }
        if let Some(id) = self.delete_confirm {
            card = card.child(self.delete_confirmation(id, cx));
        }
        card.into_any_element()
    }
    fn delete_confirmation(&self, id: i64, cx: &mut Context<Self>) -> AnyElement {
        div()
            .v_flex()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(self.line())
            .child(
                self.note(
                    self.format_text(
                        "确认删除“{0}”及其笔记？",
                        &[&self
                            .book
                            .iter()
                            .find(|e| e["id"].as_i64() == Some(id))
                            .map(|e| string(e, "word"))
                            .unwrap_or_default()],
                    ),
                ),
            )
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("confirm-delete")
                            .debug_selector(|| "book-confirm-delete".into())
                            .h(px(40.))
                            .label(self.text("确认删除"))
                            .danger()
                            .disabled(self.pending.contains("delete"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.send(
                                    "delete",
                                    "delete_vocabulary_entry",
                                    json!({"id":id}),
                                    Duration::ZERO,
                                    cx,
                                )
                            })),
                    )
                    .child(
                        Button::new("cancel-delete")
                            .h(px(40.))
                            .disabled(self.pending.contains("delete"))
                            .label(self.text("保留生词"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.delete_confirm = None;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }
    fn file_buttons(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .h_flex()
            .flex_wrap()
            .gap_2()
            .children(
                [
                    ("迁移位置", "move_vocabulary_book"),
                    ("打开已有", "open_vocabulary_book"),
                    ("导入覆盖", "import_vocabulary_book"),
                    ("导出副本", "export_vocabulary_book"),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (label, command))| {
                    Button::new(("file", i))
                        .label(self.text(label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.file_action(command, window, cx)
                        }))
                        .into_any_element()
                }),
            )
            .into_any_element()
    }
    fn quiz_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut card = self.card("AI 复习");
        if self.quiz_finished {
            card = card.child(format!(
                "完成 {} 题 · 答对 {} 题",
                self.quiz_queue.len(),
                self.quiz_queue.len() - self.wrong.len()
            ));
            for (i, entry) in self.wrong.clone().iter().enumerate() {
                card = card.child(self.card(&string(entry, "word")).child(self.md(
                    ("wrong", i),
                    string(entry, "definitionMarkdown"),
                    window,
                    cx,
                )));
            }
            if self.wrong.is_empty() {
                card = card.child(self.note("全部答对，继续保持！"));
            }
            return card
                .child(
                    Button::new("restart")
                        .label(self.text("再练一次"))
                        .primary()
                        .on_click(cx.listener(|this, _, _, cx| this.start_quiz(cx))),
                )
                .into_any_element();
        }
        if self.quiz_queue.is_empty() {
            let eligible = quiz_queue(&self.book, 50, || 0.).len();
            card = card.child(self.note(format!(
                "可复习 {} 个单词 · 本次最多 {} 题",
                eligible,
                self.prefs.quiz_count.min(eligible)
            )));
            if !self.model_ready() {
                card = card.child(self.note("请先下载并选择本地模型。")).child(
                    Button::new("quiz-settings")
                        .label(self.text("打开模型设置"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.navigate(3, window, cx);
                            this.settings_tab = 1;
                            cx.notify();
                        })),
                );
            }
            card = card
                .child(self.note("本地 AI 生成英文填空与中文释义，新加入的单词优先出现。"))
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_3()
                        .child(self.text("本次题数"))
                        .child(Input::new(&self.quiz_count).w(px(96.)).h(px(40.))),
                )
                .child(
                    Button::new("start-quiz")
                        .h(px(40.))
                        .label(self.text("开始复习"))
                        .primary()
                        .disabled(
                            !self.model_ready() || quiz_queue(&self.book, 1, || 0.).is_empty(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.start_quiz(cx))),
                );
        } else {
            card = card.child(self.note(format!(
                "{} / {}",
                self.quiz_index + 1,
                self.quiz_queue.len()
            )));
            if self.question.is_null() {
                card = card
                    .child(self.note(if self.pending.contains("question") {
                        "正在出题…"
                    } else {
                        "出题失败，请重试。"
                    }))
                    .child(
                        Button::new("retry-question")
                            .label(self.text("重试"))
                            .disabled(self.pending.contains("question"))
                            .on_click(cx.listener(|this, _, _, cx| this.next_question(cx))),
                    );
            } else {
                card = card
                    .child(
                        div()
                            .text_size(px(18. * self.prefs.scale))
                            .child(string(&self.question, "sentence")),
                    )
                    .child(string(&self.question, "translation"));
                let correct = self.question["correctIndex"].as_u64().unwrap_or(0) as usize;
                card = card.child(
                    ButtonGroup::new("quiz-options")
                        .layout(Axis::Vertical)
                        .children(
                            self.question["options"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .enumerate()
                                .map(|(i, option)| {
                                    self.choice_button(("option", i), self.choice == Some(i))
                                        .debug_selector(move || format!("quiz-option-{i}"))
                                        .h(px(40.))
                                        .justify_start()
                                        .px(px(14.))
                                        .label(format!(
                                            "{}  {}{}",
                                            ['A', 'B', 'C', 'D'][i.min(3)],
                                            option.as_str().unwrap_or(""),
                                            if self.choice.is_some() && i == correct {
                                                "  ✓"
                                            } else {
                                                ""
                                            }
                                        ))
                                        .disabled(self.choice.is_some())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.choice.is_some() {
                                                return;
                                            }
                                            this.choice = Some(i);
                                            if i != correct {
                                                if let Some(entry) =
                                                    this.quiz_queue.get(this.quiz_index)
                                                {
                                                    this.wrong.push(entry.clone());
                                                }
                                            }
                                            cx.notify();
                                        }))
                                }),
                        ),
                );
                if let Some(choice) = self.choice {
                    card = card
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(self.text(
                            if choice == correct {
                                "回答正确"
                            } else {
                                "回答错误"
                            },
                        )))
                        .child(self.format_text(
                            "正确答案：{0}",
                            &[self.question["options"][correct].as_str().unwrap_or("")],
                        ))
                        .child(string(&self.question, "explanation"))
                        .child(
                            Button::new("next-question")
                                .h(px(40.))
                                .label(self.text(if self.quiz_index + 1 == self.quiz_queue.len() {
                                    "查看结果"
                                } else {
                                    "下一题"
                                }))
                                .primary()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.quiz_index += 1;
                                    this.next_question(cx);
                                })),
                        );
                } else {
                    card = card.child(
                        Button::new("regenerate")
                            .label(self.text("换一道题"))
                            .ghost()
                            .on_click(cx.listener(|this, _, _, cx| this.next_question(cx))),
                    );
                }
            }
        }
        card.into_any_element()
    }
    fn appearance_section(&self, title: &str, detail: String, first: bool) -> Div {
        div()
            .v_flex()
            .gap(px(12.))
            .when(!first, |d| {
                d.pt(px(13.)).border_t_1().border_color(self.line())
            })
            .child(
                div()
                    .h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(15. * self.prefs.scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.text(title)),
                    )
                    .child(self.note(detail)),
            )
    }
    fn cache_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.card("查询缓存")
            .child(self.note(self.format_text("{0} 个单词", &[&self.cache.len().to_string()])))
            .child(
                ButtonGroup::new("cache-limits").children([50, 100, 200, 500].into_iter().map(
                    |n| {
                        self.choice_button(("cache-limit", n), n == self.prefs.cache_limit)
                            .debug_selector(move || format!("cache-limit-{n}"))
                            .label(n.to_string())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.prefs.cache_limit = n;
                                this.cache.trim(n);
                                let _ = this.cache_tx.send(this.cache.snapshot());
                                this.persist(cx);
                            }))
                    },
                )),
            )
            .child(
                Button::new("clear-cache")
                    .label(self.text("清空查询缓存"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cache.clear();
                        let _ = this.cache_tx.send(this.cache.snapshot());
                        this.status = "缓存已清空".into();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
    fn settings_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut page = div().v_flex().gap_4().child(
            div()
                .h_flex()
                .gap_1()
                .p_1()
                .rounded(px(12.))
                .bg(self.surface(0.69))
                .children(
                    [
                        ("外观", "icons/palette.svg"),
                        ("字典", "icons/book-open.svg"),
                        ("软件信息", "icons/info.svg"),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (label, icon))| {
                        Button::new(("settings-tab", i))
                            .debug_selector(move || format!("settings-tab-{i}"))
                            .icon(Icon::default().path(icon).size(px(13.)))
                            .text_size(px(12. * self.prefs.scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .label(self.text(label))
                            .flex_1()
                            .ghost()
                            .h(px(38.))
                            .text_color(rgb(self.prefs.accent()))
                            .when(i == self.settings_tab, |b| {
                                b.selected(true).bg(self.surface(0.93))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings_tab = i;
                                cx.notify();
                            }))
                    }),
                ),
        );
        match self.settings_tab {
            0 => {
                let language = self.prefs.language.clone();
                let weak = cx.weak_entity();
                let language_control = Button::new("ui-language")
                    .h(px(40.))
                    .w_full()
                    .justify_start()
                    .bg(self.surface(0.45))
                    .border_color(self.edge())
                    .child(
                        div()
                            .h_flex()
                            .w(px((f32::from(window.bounds().size.width) - 112.).max(200.)))
                            .justify_between()
                            .child(if language == "en" {
                                "English"
                            } else {
                                "简体中文"
                            })
                            .child(Icon::default().path("icons/chevron-down.svg").size(px(12.))),
                    )
                    .dropdown_menu(move |menu, _, _| {
                        let zh = weak.clone();
                        let en = weak.clone();
                        menu.item(
                            PopupMenuItem::new("简体中文").on_click(move |_, window, cx| {
                                let _ = zh.update(cx, |this, cx| {
                                    this.prefs.language = "zh".into();
                                    this.refresh_locale(window, cx);
                                    this.persist(cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new("English").on_click(move |_, window, cx| {
                                let _ = en.update(cx, |this, cx| {
                                    this.prefs.language = "en".into();
                                    this.refresh_locale(window, cx);
                                    this.persist(cx);
                                });
                            }),
                        )
                    });
                let themes = [
                    ("红色", 0xdf5d68),
                    ("橙色", 0xeb8c43),
                    ("黄色", 0xd9a91c),
                    ("绿色", 0x49a86e),
                    ("青色", 0x087977),
                    ("蓝色", 0x4e86d8),
                    ("紫色", 0x706bdd),
                    ("紫罗兰", 0x9a67cd),
                    ("黑色", 0x112831),
                ];
                let selected = themes
                    .iter()
                    .find(|(_, c)| *c == self.prefs.theme)
                    .map(|(n, _)| *n)
                    .unwrap_or("青色");
                let swatches = ButtonGroup::new("theme-colors").children(
                    themes.into_iter().enumerate().map(|(i, (label, color))| {
                        self.choice_button(("theme", i), color == self.prefs.theme)
                            .debug_selector(move || format!("theme-{i}"))
                            .flex_1()
                            .min_w_0()
                            .px_0()
                            .h(px(58.))
                            .tooltip(self.text(label))
                            .child(
                                div()
                                    .v_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .size(px(18.))
                                            .rounded(px(5.))
                                            .bg(rgb(color))
                                            .border_1()
                                            .border_color(self.surface(0.8)),
                                    )
                                    .child(div().text_size(px(11.)).child(self.text(label))),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.prefs.theme = color;
                                this.prefs.dark = color == 0x112831;
                                configure_theme(&this.prefs, Some(window), cx);
                                this.persist(cx);
                            }))
                    }),
                );
                page = page.child(
                    self.card("")
                        .p(px(20.))
                        .gap(px(13.))
                        .child(
                            self.appearance_section(
                                "界面语言",
                                if self.prefs.language == "en" {
                                    "English".into()
                                } else {
                                    "简体中文".into()
                                },
                                true,
                            )
                            .child(language_control),
                        )
                        .child(
                            self.appearance_section("点击关闭按钮时", String::new(), false)
                                .child(
                                    ButtonGroup::new("close-behavior").children(
                                        [
                                            ("close-to-tray", "最小化到系统托盘", true),
                                            ("close-to-quit", "退出应用", false),
                                        ]
                                        .map(
                                            |(id, label, to_tray)| {
                                                self.choice_button(
                                                    id,
                                                    self.prefs.close_to_tray == to_tray,
                                                )
                                                .debug_selector(move || id.into())
                                                .label(self.text(label))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.prefs.close_to_tray = to_tray;
                                                    this.persist(cx);
                                                }))
                                            },
                                        ),
                                    ),
                                )
                                .when(self.prefs.close_to_tray, |section| {
                                    section.child(self.note(self.text(
                                        "可从托盘菜单退出。系统托盘不可用时，窗口会最小化。",
                                    )))
                                }),
                        )
                        .child(
                            self.appearance_section("界面主题", self.text(selected), false)
                                .child(swatches),
                        )
                        .child(
                            self.appearance_section("界面字体", font_label(&self.prefs), false)
                                .child(Select::new(&self.font_select).h(px(40.)).w_full()),
                        )
                        .child(
                            self.appearance_section(
                                "界面缩放",
                                format!("{:.2}×", self.prefs.scale),
                                false,
                            )
                            .child(gpui_component::slider::Slider::new(&self.scale_slider)),
                        ),
                );
            }
            1 => {
                let row_height = px(38.);
                let mut choices = Vec::new();
                let mut grips = div().v_flex();
                for &i in &self.prefs.source_order {
                    let enabled = self.prefs.enabled_sources.contains(&i);
                    let on_drop = || {
                        cx.listener(move |this, drag: &SourceDrag, _, cx| {
                            this.drop_source(drag.source, i, cx)
                        })
                    };
                    choices.push(
                        self.choice_button(("enabled", i), enabled)
                            .debug_selector(move || format!("enabled-{i}"))
                            .h(row_height)
                            .justify_start()
                            .on_drop(on_drop())
                            .label(format!(
                                "{} {}",
                                if enabled { "✓" } else { "○" },
                                self.text(SOURCE_NAMES[i])
                            ))
                            .disabled(
                                (enabled && self.prefs.enabled_sources.len() == 1)
                                    || (!enabled && self.prefs.enabled_sources.len() == 4),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.prefs.enabled_sources.contains(&i) {
                                    this.prefs.enabled_sources.retain(|s| *s != i);
                                } else {
                                    this.prefs.enabled_sources.push(i);
                                }
                                if !this.prefs.enabled_sources.contains(&this.nav.source) {
                                    this.nav.source = this.prefs.enabled_sources[0];
                                    this.nav.result = Value::Null;
                                }
                                this.persist(cx);
                            })),
                    );
                    grips = grips.child(
                        div()
                            .id(("source-grip", i))
                            .on_drop(on_drop())
                            .track_focus(&self.source_focus[i])
                            .h_flex()
                            .h(row_height)
                            .px_2()
                            .cursor(CursorStyle::OpenHand)
                            .child("⋮⋮")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, _| {
                                    this.source_focus[i].focus(window)
                                }),
                            )
                            .on_drag(
                                SourceDrag {
                                    source: i,
                                    title: self.text(SOURCE_NAMES[i]),
                                },
                                |drag, _, _, cx| cx.new(|_| drag.clone()),
                            )
                            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                                let direction = match event.keystroke.key.as_str() {
                                    "up" | "left" => -1_i32,
                                    "down" | "right" => 1,
                                    _ => return,
                                };
                                if let Some(index) =
                                    this.prefs.source_order.iter().position(|s| *s == i)
                                {
                                    let target = (index as i32 + direction).clamp(0, 4) as usize;
                                    this.move_source(i, this.prefs.source_order[target], cx);
                                    cx.stop_propagation();
                                }
                            })),
                    );
                }
                let sources = self.card("查询来源（启用 1–4 个）").child(
                    div()
                        .h_flex()
                        .gap_2()
                        .child(
                            ButtonGroup::new("enabled-sources")
                                .layout(Axis::Vertical)
                                .multiple(true)
                                .children(choices),
                        )
                        .child(grips),
                );
                page = page
                    .child(
                        sources.child(Input::new(&self.api_key)).child(
                            Button::new("suggestions")
                                .label(self.text(if self.prefs.suggestions {
                                    "输入建议：开"
                                } else {
                                    "输入建议：关"
                                }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.prefs.suggestions = !this.prefs.suggestions;
                                    this.persist(cx);
                                })),
                        ),
                    )
                    .child(self.model_settings(cx))
                    .child(
                        self.card("AI 提示词")
                            .child(self.note("查词"))
                            .child(Input::new(&self.dict_prompt).h(px(170.)))
                            .child(self.note("翻译"))
                            .child(Input::new(&self.trans_prompt).h(px(140.))),
                    );
                page = page
                    .child(self.cache_settings(cx))
                    .child(self.sync_settings(cx));
            }
            _ => {
                page = page.child(
                    self.card("Aurora Dict")
                        .child(self.format_text("版本 {0}", &[env!("CARGO_PKG_VERSION")]))
                        .child(self.note("极光字典 · 为从容学习而设计"))
                        .child(self.text("作者：TheOneGIS"))
                        .child(
                            Button::new("contact")
                                .label("614106917@qq.com")
                                .ghost()
                                .on_click(|_, _, cx| cx.open_url("mailto:614106917@qq.com")),
                        )
                        .child(
                            Button::new("homepage")
                                .label("theonegis.github.io")
                                .ghost()
                                .on_click(|_, _, cx| cx.open_url("https://theonegis.github.io")),
                        )
                        .child(self.note("许可证：PolyForm Noncommercial 1.0.0"))
                        .child(self.note("捐赠支持开发"))
                        .child(
                            div()
                                .h_flex()
                                .flex_wrap()
                                .gap_4()
                                .child(
                                    div()
                                        .v_flex()
                                        .gap_2()
                                        .child(
                                            img(ImageSource::Resource(Resource::Embedded(
                                                "wechat.jpg".into(),
                                            )))
                                            .w(px(150.))
                                            .h(px(170.)),
                                        )
                                        .child(self.note("微信")),
                                )
                                .child(
                                    div()
                                        .v_flex()
                                        .gap_2()
                                        .child(
                                            img(ImageSource::Resource(Resource::Embedded(
                                                "alipay.jpg".into(),
                                            )))
                                            .w(px(150.))
                                            .h(px(170.)),
                                        )
                                        .child(self.note("支付宝")),
                                ),
                        ),
                );
            }
        }
        if self.settings_tab == 1 {
            page = page.child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        Button::new("reset-dictionary-prompt")
                            .label(self.text("恢复默认查词提示词"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dict_prompt.update(cx, |s, cx| {
                                    s.set_value(
                                        Preferences::default().dictionary_prompt,
                                        window,
                                        cx,
                                    )
                                })
                            })),
                    )
                    .child(
                        Button::new("reset-translation-prompt")
                            .label(self.text("恢复默认翻译提示词"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.trans_prompt.update(cx, |s, cx| {
                                    s.set_value(
                                        Preferences::default().translation_prompt,
                                        window,
                                        cx,
                                    )
                                })
                            })),
                    ),
            );
        }
        page = page.child(
            div()
                .id("settings-actions")
                .debug_selector(|| "settings-actions".into())
                .h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    Button::new("reset-settings")
                        .h(px(40.))
                        .label(self.text("恢复默认设置"))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.reset_settings(window, cx)),
                        ),
                )
                .child(
                    Button::new("apply-settings")
                        .h(px(40.))
                        .label(self.text("保存设置"))
                        .primary()
                        .on_click(
                            cx.listener(|this, _, window, cx| this.apply_settings(window, cx)),
                        ),
                ),
        );
        let _ = window;
        page.into_any_element()
    }
    fn model_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut card = self
            .card("本地模型")
            .w_full()
            .min_w_0()
            .child(self.note(string(&self.llm, "message")))
            .child(ButtonGroup::new("download-source").children(
                [("mirror", "镜像下载"), ("official", "官方下载")].map(|(id, label)| {
                    self.choice_button(id, self.prefs.download_source == id)
                        .debug_selector(move || id.into())
                        .label(self.text(label))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.prefs.download_source = id.into();
                            this.persist(cx);
                        }))
                }),
            ));
        if self.download_error.is_some() {
            let summary =
                self.format_text("{0} 下载失败，请重试或查看详情。", &[&self.download_model]);
            card = card.child(
                div()
                    .h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        self.note(summary)
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(0xb54d61)),
                    )
                    .child(
                        Button::new("download-details")
                            .debug_selector(|| "download-details".into())
                            .outline()
                            .label(self.text("查看详情"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.show_download_error(window, cx)
                            })),
                    ),
            );
        }
        let row_height = px(60.);
        let mut choices = Vec::new();
        let mut details = div().v_flex().flex_1().min_w_0();
        for (i, model) in MODELS.iter().enumerate() {
            let state = self.llm["models"]
                .as_array()
                .and_then(|a| a.iter().find(|m| m["modelId"] == *model))
                .cloned()
                .unwrap_or(Value::Null);
            let installed = state["installed"].as_bool().unwrap_or(false);
            let progress = self.progress.get(*model).cloned().unwrap_or(state.clone());
            let downloaded = progress["downloadedBytes"]
                .as_u64()
                .or_else(|| state["partialBytes"].as_u64())
                .unwrap_or(0);
            let status = if installed {
                self.format_text(
                    "已安装 · {0} MB",
                    &[&format!(
                        "{:.0}",
                        state["sizeBytes"].as_u64().unwrap_or(0) as f64 / 1048576.
                    )],
                )
            } else {
                self.format_text(
                    "已下载 {0} MB",
                    &[&format!("{:.1}", downloaded as f64 / 1048576.)],
                )
            };
            let actions = div().id(("model-actions", i)).debug_selector(move || format!("model-actions-{i}")).h_flex().flex_shrink_0().gap_2()
                .when(!installed, |d| d.child(
                    Button::new(("download", i)).outline().h(px(32.))
                        .label(self.text(if downloaded > 0 { "继续下载" } else { "下载" }))
                        .disabled(self.pending.contains("download"))
                        .on_click(cx.listener(move |this, _, _, cx| this.send("download", "download_llm_model", json!({"modelId":MODELS[i],"downloadSource":this.prefs.download_source}), Duration::ZERO, cx)))
                ))
                .when(installed, |d| d
                    .child(Button::new(("prepare", i)).outline().h(px(32.)).label(self.text("加载"))
                        .disabled(self.pending.contains("prepare"))
                        .on_click(cx.listener(move |this, _, _, cx| this.send("prepare", "prepare_llm", json!({"modelId":MODELS[i]}), Duration::ZERO, cx))))
                    .child(Button::new(("remove-model", i)).outline().h(px(32.)).label(self.text("删除"))
                        .on_click(cx.listener(move |this, _, _, cx| this.send("remove-model", "delete_llm_model", json!({"modelId":MODELS[i]}), Duration::ZERO, cx))))
                );
            choices.push(
                self.choice_button(("model", i), i == self.prefs.model && installed)
                    .debug_selector(move || format!("model-{i}"))
                    .h(row_height)
                    .px_2()
                    .disabled(!installed)
                    .label(format!(
                        "{}{}",
                        if i == self.prefs.model { "✓ " } else { "" },
                        model
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.prefs.model = i;
                        this.persist(cx);
                    })),
            );
            let mut info = div().v_flex().flex_1().min_w_0().child(self.note(status));
            if !installed && downloaded > 0 {
                let total = progress["totalBytes"]
                    .as_u64()
                    .or_else(|| state["totalBytes"].as_u64());
                if let Some(total) = total.filter(|n| *n > 0) {
                    let percent = (downloaded as f32 / total as f32 * 100.).min(100.);
                    info = div()
                        .v_flex()
                        .gap_1()
                        .flex_1()
                        .min_w_0()
                        .child(
                            gpui_component::progress::Progress::new()
                                .value(percent)
                                .bg(rgb(self.prefs.theme)),
                        )
                        .child(self.note(format!(
                            "{:.1} / {:.1} MB · {:.0}%",
                            downloaded as f64 / 1048576.,
                            total as f64 / 1048576.,
                            percent
                        )));
                }
            }
            details = details.child(
                div()
                    .id(("model-row", i))
                    .debug_selector(move || format!("model-row-{i}"))
                    .w_full()
                    .min_w_0()
                    .h_flex()
                    .h(row_height)
                    .gap_2()
                    .child(info)
                    .child(actions),
            );
        }
        card.child(
            div()
                .h_flex()
                .gap_3()
                .child(
                    ButtonGroup::new("models")
                        .layout(Axis::Vertical)
                        .children(choices),
                )
                .child(details),
        )
        .into_any_element()
    }
    fn sync_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let enabled = self.sync["enabled"].as_bool().unwrap_or(false);
        let mut card = self.card("设备与同步").child(
            Button::new("sync-toggle")
                .label(self.text(if enabled {
                    "局域网同步：开"
                } else {
                    "局域网同步：关"
                }))
                .disabled(self.pending.contains("toggle-sync"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.send(
                        "toggle-sync",
                        "lan_sync_enable",
                        json!({"enabled":!enabled}),
                        Duration::ZERO,
                        cx,
                    )
                })),
        );
        if enabled {
            card = card.child(self.note(format!(
                "{} · {}:{}",
                string(&self.sync, "name"),
                string(&self.sync, "host"),
                self.sync["port"].as_u64().unwrap_or(0)
            )));
            if !string(&self.sync, "discoveryError").is_empty() {
                card =
                    card.child(self.note("自动发现暂不可用，可填写本机局域网 IP 后生成配对码。"));
            }
            card = card.child(Input::new(&self.manual_host)).child(
                Button::new("pair")
                    .label(self.text("配对手机 / 刷新二维码"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let host = this.manual_host.read(cx).value().to_string();
                        this.send(
                            "pair",
                            "lan_sync_pairing",
                            json!({"host":if host.trim().is_empty(){None}else{Some(host)}}),
                            Duration::ZERO,
                            cx,
                        );
                    })),
            );
            if !self.pair.is_null() {
                let payload = self.pair["pairing"].to_string();
                if let Some(asset) = &self.pair_asset {
                    card = card.child(
                        div().p_3().bg(rgb(0xffffff)).child(
                            img(ImageSource::Resource(Resource::Embedded(
                                asset.clone().into(),
                            )))
                            .size(px(240.)),
                        ),
                    );
                }
                card = card.child(self.note("配对码 5 分钟有效。")).child(
                    Button::new("copy-pairing")
                        .label(self.text("复制配对信息"))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(payload.clone()))
                        }),
                );
            }
            for (i, peer) in self.sync["peers"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                let id = string(peer, "id");
                card = card.child(
                    div()
                        .h_flex()
                        .justify_between()
                        .child(string(peer, "name"))
                        .child(
                            Button::new(("revoke", i))
                                .label(self.text("取消配对"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.send(
                                        "revoke",
                                        "lan_sync_revoke",
                                        json!({"device":id}),
                                        Duration::ZERO,
                                        cx,
                                    )
                                })),
                        ),
                );
            }
        }
        for (i, conflict) in self.conflicts.clone().iter().enumerate() {
            let id = string(conflict, "id");
            let version = string(&conflict["remote"], "version");
            let mut box_ = self
                .card(&self.format_text("{0} · 修改冲突", &[&string(&conflict["remote"], "word")]));
            for (j, (field, label, use_candidate)) in [
                ("candidate", "手机修改", true),
                ("remote", "电脑内容", false),
            ]
            .into_iter()
            .enumerate()
            {
                let id = id.clone();
                let version = version.clone();
                box_=box_.child(self.note(label)).child(if conflict[field]["deleted"]==true {"删除此单词".to_owned()}else{format!("{}\n{}\n{}\n{}",string(&conflict[field],"word"),string(&conflict[field],"phonetic"),string(&conflict[field],"definitionMarkdown"),string(&conflict[field],"examplesMarkdown"))}).child(Button::new(SharedString::from(format!("resolve-{i}-{j}"))).label(self.text("使用此版本")).on_click(cx.listener(move|this,_,_,cx|this.send("resolve","lan_sync_resolve",json!({"id":id,"useCandidate":use_candidate,"expectedVersion":version}),Duration::ZERO,cx))));
            }
            card = card.child(box_);
        }
        card.into_any_element()
    }
    fn speak(&mut self, word: &str, cx: &mut Context<Self>) {
        self.pronounce(word, "en-US", "", cx);
    }
    fn pronounce(&mut self, word: &str, language: &str, url: &str, cx: &mut Context<Self>) {
        if word.trim().is_empty() {
            return;
        }
        let audio = self.audio.clone();
        let generation = audio.cancel();
        let tx = self.tx.clone();
        let word = word.to_owned();
        let language = language.to_owned();
        let url = url.to_owned();
        self.serial += 1;
        let id = self.serial;
        self.latest.insert("speech".into(), id);
        self.runtime.spawn(async move {
            let reply = audio
                .play(generation, word, language, url)
                .await
                .map(|_| Value::Null);
            let _ = tx.send(("speech".into(), id, reply));
        });
        cx.notify();
    }
}
impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let titles = ["单词查询", "AI 翻译", "生词本", "设置", "背单词"];
        let width = f32::from(window.bounds().size.width);
        // Navigation size depends on the viewport and display settings only.
        // Detail pages and return links must never change its footprint.
        let compact = width < 620. || self.prefs.scale > 1.2 || self.prefs.language == "en";
        let page = match self.page {
            1 => self.translation_view(window, cx),
            2 => self.vocabulary_view(window, cx),
            3 => self.settings_view(window, cx),
            4 => self.quiz_view(window, cx),
            _ => self.query_view(window, cx),
        };
        let (tl, tr, br, bl) = match window.window_decorations() {
            Decorations::Client { tiling }
                if cfg!(target_os = "linux")
                    && !window.is_maximized()
                    && !window.is_fullscreen() =>
            {
                // Nest cleanly inside WindowBorder's 12px outer radius and 1px border.
                let radius = px(11.);
                let zero = px(0.);
                (
                    if tiling.top || tiling.left { zero } else { radius },
                    if tiling.top || tiling.right { zero } else { radius },
                    if tiling.bottom || tiling.right { zero } else { radius },
                    if tiling.bottom || tiling.left { zero } else { radius },
                )
            }
            _ => (px(0.), px(0.), px(0.), px(0.)),
        };
        let uses_system_caption = cfg!(all(target_os = "linux", not(test)))
            && matches!(window.window_decorations(), Decorations::Server);
        let brand = div()
            .h_flex()
            .min_w_0()
            .items_center()
            .gap(px(8.))
            .child(
                img(ImageSource::Resource(Resource::Embedded(
                    "aurora-logo.png".into(),
                )))
                .size(px(19.))
                .flex_shrink_0(),
            )
            .child(
                div()
                    .h_flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(3.))
                    .text_size(px(13.5))
                    .line_height(relative(1.))
                    .child(div().font_weight(FontWeight::BOLD).child("Aurora"))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if self.prefs.dark {
                                0xadc5cb
                            } else {
                                0x536d73
                            }))
                            .child("Dict"),
                    ),
            );
        div()
            .overflow_hidden()
            .rounded_tl(tl)
            .rounded_tr(tr)
            .rounded_br(br)
            .rounded_bl(bl)
            .id("aurora-root")
            .debug_selector(|| "aurora-root".into())
            .on_key_down(cx.listener(|this, event, window, cx| this.on_key(event, window, cx)))
            .v_flex()
            .size_full()
            .relative()
            .bg(rgb(if self.prefs.dark { 0x112831 } else { 0xedf6f6 }))
            .child(
                img(ImageSource::Resource(Resource::Embedded(
                    if self.prefs.dark {
                        "bloom-background-dark.svg"
                    } else {
                        "bloom-background-light.svg"
                    }
                    .into(),
                )))
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded_tl(tl)
                .rounded_tr(tr)
                .rounded_br(br)
                .rounded_bl(bl)
                .object_fit(ObjectFit::Fill),
            )
            .text_color(rgb(if self.prefs.dark { 0xe6f6f4 } else { 0x16383e }))
            .font_family(self.prefs.font.clone())
            .text_size(px(15. * self.prefs.scale))
            .when(!uses_system_caption, |root| {
                root.child(window_chrome::title_bar(
                    brand,
                    self.caption_background(),
                    self.title_bar_border(),
                    self.prefs.dark,
                    &self.prefs.language,
                    (tl, tr),
                    window,
                    cx,
                ))
            })
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .px(px(18.))
                    .pt(px(12.))
                    .gap(px(18.))
                    .child(
                        div()
                            .h_flex()
                            .items_start()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h(px(42.))
                                    .flex_wrap()
                                    .gap_2()
                                    .items_center()
                                    .debug_selector(|| "page-heading".into())
                                    .child(
                                        div()
                                            .text_size(px(22. * self.prefs.scale))
                                            .font_weight(FontWeight::BOLD)
                                            .child(self.text(titles[self.page])),
                                    )
                                    .when(
                                        self.page == 2
                                            && (self.book_detail_open || self.editing),
                                        |d| {
                                            d.child(
                                                Button::new("book-back")
                                                    .debug_selector(|| "book-back".into())
                                                    .ghost()
                                                    .xsmall()
                                                    .h(px(32.))
                                                    .max_w_full()
                                                    .overflow_hidden()
                                                    .label(self.text("← 生词汇总"))
                                                    .on_click(cx.listener(
                                                        |this, _, window, cx| {
                                                            this.navigate(2, window, cx)
                                                        },
                                                    )),
                                            )
                                        },
                                    )
                                    .when(
                                        self.page == 0 && !self.nav.history.is_empty(),
                                        |d| {
                                            d.child(
                                                Button::new("back")
                                                    .debug_selector(|| "graph-back".into())
                                                    .max_w_full()
                                                    .overflow_hidden()
                                                    .tooltip(self.format_text(
                                                        "← 返回 {0}",
                                                        &[self.nav.history.last().map(|v| v.0.as_str()).unwrap_or("")],
                                                    ))
                                                    .child(
                                                        div().min_w_0().truncate().child(
                                                            self.format_text(
                                                                "← 返回 {0}",
                                                                &[self.nav.history.last().map(|v| v.0.as_str()).unwrap_or("")],
                                                            ),
                                                        ),
                                                    )
                                                    .ghost()
                                                    .on_click(cx.listener(
                                                        |this, _, window, cx| {
                                                            this.back(window, cx)
                                                        },
                                                    )),
                                            )
                                        },
                                    ),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .flex_shrink_0()
                                    .gap(px(3.))
                                    .p_1()
                                    .debug_selector(|| "primary-nav".into())
                                    .rounded(px(14.))
                                    .bg(self.surface(if self.prefs.dark { 0.8 } else { 0.69 }))
                                    .border_1()
                                    .border_color(self.surface(0.88))
                                    .children(
                                        [
                                            ("单词查询", 0, "icons/search.svg"),
                                            ("AI翻译", 1, "icons/languages.svg"),
                                            ("生词本", 2, "icons/book-open.svg"),
                                            ("背单词", 4, "icons/graduation-cap.svg"),
                                            ("设置", 3, "icons/settings-2.svg"),
                                        ]
                                        .into_iter()
                                        .map(
                                            |(title, page, path)| {
                                                Button::new(("nav", page))
                                                    .debug_selector(move || format!("primary-nav-{page}"))
                                                    .xsmall()
                                                    .ghost()
                                                    .h(px(32.))
                                                    .when(compact, |b| b.w(px(36.)))
                                                    .px(px(if compact { 8. } else { 14. }))
                                                    .rounded(px(9.))
                                                    .gap(px(8.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(if self.prefs.dark {
                                                        0xc8e1e2
                                                    } else {
                                                        0x36565b
                                                    }))
                                                    .when(!compact, |b| {
                                                        b.child(
                                                            div()
                                                                .text_size(px(
                                                                    14. * self.prefs.scale
                                                                ))
                                                                .line_height(relative(1.))
                                                                .child(self.text(title)),
                                                        )
                                                    })
                                                    .tooltip(self.text(title))
                                                    .icon(
                                                        Icon::default()
                                                            .path(path)
                                                            .size(px(14.)),
                                                    )
                                                    .when(page == self.page, |b| {
                                                        b.selected(true)
                                                            .bg(self.soft_accent())
                                                            .text_color(rgb(self
                                                                .prefs
                                                                .accent()))
                                                            .border_1()
                                                            .border_color(
                                                                Hsla::from(rgb(self
                                                                    .prefs
                                                                    .accent()))
                                                                .alpha(0.12),
                                                            )
                                                    })
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.navigate(page, window, cx)
                                                        },
                                                    ))
                                            },
                                        ),
                                    ),
                            ),
                    )
                    .when(!self.error.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(0xb54d61))
                                .child(self.text(&self.error)),
                        )
                    })
                    .children(
                        self.request_errors
                            .iter()
                            .filter(|(key, _)| {
                                !key.starts_with("lookup-")
                                    || **key == format!("lookup-{}", self.nav.source)
                            })
                            .map(|(_, e)| {
                                self.note(e.clone())
                                    .text_color(rgb(0xb54d61))
                                    .into_any_element()
                            }),
                    )
                    .when(
                        !self.status.is_empty() && self.status != "内容已保存",
                        |d| d.child(self.note(self.status.clone())),
                    )
                    .when(self.leave_page.is_some(), |d| {
                        d.child(
                            self.card("")
                                .child(self.text("当前笔记尚未保存，是否放弃修改？"))
                                .child(
                                    div()
                                        .h_flex()
                                        .gap_2()
                                        .child(
                                            Button::new("discard")
                                                .label(self.text("放弃修改"))
                                                .on_click(cx.listener(
                                                    |this, _, window, cx| {
                                                        this.discard_and_leave(window, cx);
                                                    },
                                                )),
                                        )
                                        .child(
                                            Button::new("keep-editing")
                                                .label(self.text("继续编辑"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.leave_page = None;
                                                    this.pending_lookup = None;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id("page-scroll")
                            .track_scroll(&self.page_scroll)
                            .debug_selector(|| "page-scroll".into())
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .when(self.page == 2 && self.book_detail_open && !self.editing, |d| {
                                d.track_focus(&self.list_focus)
                            })
                            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                                // Navigation replaces the clicked card before the second
                                // click. Its old position may be below the new detail card.
                                if this.page == 2
                                    && this.book_detail_open
                                    && !this.editing
                                    && event.click_count() == 2
                                    && this.book_opened_by_click.is_some_and(|time| {
                                        time.elapsed() < Duration::from_millis(600)
                                    })
                                {
                                    this.edit(this.selected_entry(), window, cx);
                                }
                            }))
                            .child(page),
                    ),
            )
            .child(
                div()
                    .h(px((18. * self.prefs.scale + 8.).max(27.)))
                    .flex_shrink_0()
                    .rounded_br(br)
                    .rounded_bl(bl)
                    .bg(self.surface(if self.prefs.dark { 0.8 } else { 0.69 }))
                    .px_4()
                    .border_t_1()
                    .border_color(self.line())
                    .child(self.note("● 离线优先字典  |  为从容学习而设计")),
            )
            .children(Root::render_dialog_layer(window, cx))
    }
}
