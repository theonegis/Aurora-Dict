# Aurora patch

Upstream: gpui-component 0.5.1, Apache-2.0 (LICENSE-APACHE).
Source: https://crates.io/crates/gpui-component/0.5.1

- `src/text/text_view.rs`: expose the existing selection with `selected_text(&App)`, preserving the clipboard and raw selected text. Initiate selection with the left mouse button so right-click menus preserve the selection.
- `src/text/style.rs`, `inline.rs`, `node.rs`, `mod.rs`, and the new `dictionary_pos.rs`: add an opt-in `TextViewStyle::dictionary_pos_font` setting. Standalone POS labels and explicit line-leading abbreviations use a bold italic serif font. Markdown data, links, selection offsets and ordinary prose are preserved; code blocks keep their own typography. Aurora enables this only for dictionary/note Markdown views.

- `src/button/button.rs`: use the computed hover foreground instead of the upstream hardcoded red, preserving the configured theme and destructive variants.

Other upstream source and locale files remain the published 0.5.1 files.

- InputState offers an opt-in selection context-menu extension after standard editing commands. Masked fields suppress the extension; application callbacks hold weak view references.
- Popup menu rows expose stable debug selectors for simulated pointer integration tests.
- `src/menu/context_menu.rs` and `popup_menu.rs` support per-item menu IDs, respect hit testing for clipped and covered elements, and honor the theme's shadow setting. Popups block clicks through disabled items to the editor underneath.
- `src/text/text_view.rs` and `inline.rs` expose `word_at_position` using the rendered glyph layouts for Latin words and contiguous Han text. Links only open on visible left clicks.
