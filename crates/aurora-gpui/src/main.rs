#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
//! Native desktop shell. All IO and inference run on the shared service runtime.
mod assets;
mod audio;
mod diagnostics;
mod download_error;
mod scroll_overlay;
mod views;
mod window_chrome;
mod window_constraints;
use aurora_desktop_services::{dispatch, AppHandle};
use aurora_gpui::{
    model::{quiz_queue, Navigation},
    preferences::{Preferences, MODELS, SOURCES},
    query_cache::QueryCache,
    window_size,
};
use gpui::{prelude::*, *};
use gpui_component::{
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    select::{SearchableVec, Select, SelectEvent, SelectState},
    text::TextView,
    Root, StyledExt, Theme, ThemeMode,
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{mpsc, Arc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

struct ServiceRuntime(Arc<tokio::runtime::Runtime>);
impl Global for ServiceRuntime {}
struct ActiveDesktop(WeakEntity<Desktop>);
impl Global for ActiveDesktop {}
actions!(aurora, [Quit]);
type Reply = (String, u64, Result<Value, String>);
struct LookupRequest {
    cache_key: String,
    query: String,
    source: usize,
}
struct Desktop {
    services: AppHandle,
    _native_chrome: window_chrome::Observer,
    _resize_limits: window_constraints::Observer,
    runtime: Arc<tokio::runtime::Runtime>,
    audio: Arc<audio::Audio>,
    tx: mpsc::Sender<Reply>,
    rx: mpsc::Receiver<Reply>,
    events: tokio::sync::broadcast::Receiver<(String, Value)>,
    input: Entity<InputState>,
    list_focus: FocusHandle,
    source_focus: Vec<FocusHandle>,
    book_search: Entity<InputState>,
    translation_input: Entity<InputState>,
    word: Entity<InputState>,
    phonetic: Entity<InputState>,
    definition: Entity<InputState>,
    examples: Entity<InputState>,
    api_key: Entity<InputState>,
    dict_prompt: Entity<InputState>,
    trans_prompt: Entity<InputState>,
    manual_host: Entity<InputState>,
    quiz_count: Entity<InputState>,
    font: Entity<InputState>,
    font_select: Entity<SelectState<SearchableVec<String>>>,
    scale_slider: Entity<gpui_component::slider::SliderState>,
    prefs: Preferences,
    prefs_path: PathBuf,
    resize_save_task: Option<Task<()>>,
    resize_save_pending: bool,
    page: usize,
    page_scroll: ScrollHandle,
    nav: Navigation,
    serial: u64,
    latest: HashMap<String, u64>,
    lookup_keys: HashMap<u64, LookupRequest>,
    inference_settings: Value,
    deleting_id: Option<i64>,
    pending: HashSet<String>,
    file_changes_book: bool,
    #[cfg(test)]
    service_fixtures: HashMap<String, Value>,
    status: String,
    error: String,
    request_errors: HashMap<String, String>,
    download_model: String,
    download_error: Option<download_error::DownloadError>,
    suggestions: Vec<String>,
    suggestion_index: Option<usize>,
    selected_word: String,
    last_sync_poll: std::time::Instant,
    dictionary_ready: bool,
    book: Vec<Value>,
    book_generation: u64,
    book_detail_open: bool,
    book_opened_by_click: Option<std::time::Instant>,
    selected: Option<i64>,
    edit_id: Option<i64>,
    editing: bool,
    edit_version: Option<String>,
    edit_original: Value,
    saving_draft: Option<Value>,
    pending_lookup: Option<String>,
    lookup_needs_refresh: bool,
    dirty: bool,
    delete_confirm: Option<i64>,
    leave_page: Option<usize>,
    graph: Value,
    graph_history: Vec<Value>,
    graph_open: bool,
    mnemonic: Value,
    translation: Value,
    llm: Value,
    progress: HashMap<String, Value>,
    sync: Value,
    pair: Value,
    pair_asset: Option<String>,
    conflicts: Vec<Value>,
    book_status: Value,
    section: usize,
    expanded_content: HashSet<String>,
    book_tools: bool,
    settings_tab: usize,
    quiz_queue: Vec<Value>,
    quiz_index: usize,
    question: Value,
    choice: Option<usize>,
    wrong: Vec<Value>,
    quiz_finished: bool,
    cache: QueryCache,
    cache_tx: tokio::sync::mpsc::UnboundedSender<Value>,
    _subscriptions: Vec<Subscription>,
}
impl Desktop {
    fn new(
        services: AppHandle,
        mut prefs: Preferences,
        prefs_path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if !prefs_path.exists() {
            let legacy = prefs_path.with_file_name(".window-state.json");
            if prefs.restore_legacy_size(&legacy, window.scale_factor()) {
                window.resize(size(px(prefs.width), px(prefs.height)));
            }
        }
        let mk = |hint: &str, multi: bool, window: &mut Window, cx: &mut Context<Self>| {
            let desktop = cx.weak_entity();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .multi_line(multi)
                    .placeholder(aurora_gpui::locale::text(&prefs.language, hint))
                    .extend_context_menu(move |menu, selected, _, cx| {
                        Self::input_selection_menu(menu, selected, &desktop, cx)
                    })
            })
        };
        diagnostics::event("Preparing native controls");
        cx.set_global(ActiveDesktop(cx.weak_entity()));
        let list_focus = cx.focus_handle();
        let source_focus = (0..5).map(|_| cx.focus_handle()).collect();
        let input = mk("输入英文查中文，输入中文查英文", false, window, cx);
        let book_search = mk("搜索生词或内容", false, window, cx);
        let translation_input = mk("输入需要翻译的中文或英文文本", true, window, cx);
        let word = mk("单词", false, window, cx);
        let phonetic = mk("音标", false, window, cx);
        let definition = mk("## 释义", true, window, cx);
        let examples = mk("## 例句", true, window, cx);
        let api_key = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Merriam-Webster API Key")
        });
        let dict_prompt = mk("查词系统提示词", true, window, cx);
        let trans_prompt = mk("翻译系统提示词", true, window, cx);
        let manual_host = mk("电脑局域网地址（可选）", false, window, cx);
        let quiz_count = mk("每次题数 1–50", false, window, cx);
        let font = mk("系统字体名称", false, window, cx);
        let mut fonts = cx.text_system().all_font_names();
        fonts.retain(|name| name != &Preferences::default().font);
        fonts.insert(0, aurora_gpui::locale::text(&prefs.language, "系统默认"));
        if !fonts.contains(&font_label(&prefs)) {
            fonts.push(font_label(&prefs));
        }
        let font_select = cx.new(|cx| {
            SelectState::new(SearchableVec::new(fonts), None, window, cx).searchable(true)
        });
        font_select.update(cx, |state, cx| {
            state.set_selected_value(&font_label(&prefs), window, cx)
        });
        for (entity, value) in [
            (&api_key, prefs.api_key.clone()),
            (&dict_prompt, prefs.dictionary_prompt.clone()),
            (&trans_prompt, prefs.translation_prompt.clone()),
            (&quiz_count, prefs.quiz_count.to_string()),
            (&font, prefs.font.clone()),
        ] {
            entity.update(cx, |s, cx| s.set_value(value, window, cx));
        }
        let scale_slider = cx.new(|_| {
            gpui_component::slider::SliderState::new()
                .min(0.5)
                .max(2.)
                .step(0.05)
                .default_value(prefs.scale)
        });
        let (tx, rx) = mpsc::channel();
        let events = services.subscribe();
        let mut subscriptions = vec![];
        subscriptions.push(
            cx.subscribe_in(&scale_slider, window, |this, _, event, window, cx| {
                let gpui_component::slider::SliderEvent::Change(
                    gpui_component::slider::SliderValue::Single(scale),
                ) = event
                else {
                    return;
                };
                this.prefs.scale = *scale;
                configure_theme(&this.prefs, Some(window), cx);
                this.persist(cx);
            }),
        );
        subscriptions.push(
            cx.subscribe_in(&font_select, window, |this, _, event, window, cx| {
                if let SelectEvent::Confirm(Some(font)) = event {
                    let font = if font == "系统默认" || font == "System default" {
                        Preferences::default().font
                    } else {
                        font.clone()
                    };
                    this.font
                        .update(cx, |s, cx| s.set_value(font.clone(), window, cx));
                    this.prefs.font = font.clone();
                    configure_theme(&this.prefs, Some(window), cx);
                    this.persist(cx);
                }
            }),
        );
        subscriptions.push(cx.subscribe_in(
            &input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } if this.page == 0 => {
                    if let Some(word) = this
                        .suggestion_index
                        .and_then(|i| this.suggestions.get(i))
                        .cloned()
                    {
                        this.input.update(cx, |s, cx| s.set_value(word, window, cx));
                    }
                    this.lookup(cx);
                }
                InputEvent::Change => {
                    this.suggestion_index = None;
                    if this.page == 0 && this.prefs.suggestions {
                        let query = this.input.read(cx).value().to_string();
                        if query.trim().is_empty() {
                            this.suggestions.clear();
                            this.invalidate("suggest");
                        } else {
                            this.send(
                                "suggest",
                                "suggest_local_words",
                                json!({"query":query}),
                                Duration::from_millis(120),
                                cx,
                            );
                        }
                    }
                }
                _ => {}
            },
        ));
        subscriptions.push(
            cx.subscribe_in(&book_search, window, |_this, _, event, _, cx| {
                if matches!(event, InputEvent::Change | InputEvent::PressEnter { .. }) {
                    cx.notify();
                }
            }),
        );
        for entity in [&word, &phonetic, &definition, &examples] {
            subscriptions.push(cx.subscribe_in(entity, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) && this.editing {
                    this.dirty = this.draft(cx) != this.edit_original;
                    cx.notify();
                }
            }));
        }
        subscriptions.push(cx.observe_window_activation(window, |_, window, _| {
            window_chrome::after_native_layout(window);
        }));
        subscriptions.push(cx.observe_window_bounds(window, |this, window, cx| {
            window_chrome::after_native_layout(window);
            // Observe only: a corrective resize here fights the OS drag loop.
            if window.is_maximized() || window.is_fullscreen() {
                return;
            }
            let bounds = window.bounds().size;
            let (width, height) =
                window_size::clamp(f32::from(bounds.width), f32::from(bounds.height));
            if (this.prefs.width - width).abs() > 1.0 || (this.prefs.height - height).abs() > 1.0 {
                this.prefs.width = width;
                this.prefs.height = height;
                this.resize_save_pending = true;
                this.resize_save_task = Some(cx.spawn_in(window, async move |view, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(500))
                        .await;
                    let _ = view.update_in(cx, |this, _, cx| this.flush_resize_preferences(cx));
                }));
            }
        }));
        cx.spawn_in(window, async move |entity, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            if entity
                .update_in(cx, |this, window, cx| this.poll(window, cx))
                .is_err()
            {
                break;
            }
        })
        .detach();
        let closing = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let busy = closing
                .update(cx, |this, cx| {
                    this.flush_resize_preferences(cx);
                    if this.pending.contains("save") {
                        this.error = "正在保存，请稍候。".into();
                        cx.notify();
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
            if busy {
                return false;
            }
            let dirty = closing
                .update(cx, |this, _| this.editing && this.dirty)
                .unwrap_or(false);
            if !dirty {
                return true;
            }
            let language = closing
                .update(cx, |this, _| this.prefs.language.clone())
                .unwrap_or_else(|_| "zh".into());
            let tr = |s: &str| aurora_gpui::locale::text(&language, s);
            let answer = window.prompt(
                PromptLevel::Warning,
                &tr("笔记尚未保存"),
                Some(&tr("关闭窗口将放弃当前草稿。")),
                &[tr("继续编辑").as_str(), tr("放弃并关闭").as_str()],
                cx,
            );
            let view = closing.clone();
            let mut window_context = window.to_async(cx);
            cx.spawn(async move |_| {
                if answer.await == Ok(1) {
                    let _ = window_context.update(|window, cx| {
                        let _ = view.update(cx, |this, _| this.dirty = false);
                        window.remove_window();
                    });
                }
            })
            .detach();
            false
        });
        let source = prefs.enabled_sources[0];
        let runtime = cx
            .try_global::<ServiceRuntime>()
            .map(|r| r.0.clone())
            .unwrap_or_else(|| Arc::new(tokio::runtime::Runtime::new().expect("service runtime")));
        let cache_path = prefs_path.with_file_name("gpui-query-cache.json");
        let mut cache = QueryCache::load(&cache_path);
        cache.trim(prefs.cache_limit);
        let (cache_tx, mut cache_rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
        let cache_events = services.clone();
        runtime.spawn(async move {
            while let Some(mut value) = cache_rx.recv().await {
                while let Ok(newer) = cache_rx.try_recv() {
                    value = newer;
                }
                let staging = cache_path.with_extension("json.tmp");
                let result = async {
                    tokio::fs::write(&staging, value.to_string()).await?;
                    tokio::fs::rename(&staging, &cache_path).await
                }
                .await;
                if let Err(e) = result {
                    let _ = cache_events.emit("cache-write-error", e.to_string());
                }
            }
        });
        let inference_settings = inference_settings(&prefs);
        let dictionary_ready = services
            .path()
            .app_data_dir()
            .map(|d| d.join("aurora-dictionary.sqlite3").is_file())
            .unwrap_or(false);
        let mut this = Self {
            _native_chrome: window_chrome::observe(window),
            _resize_limits: window_constraints::observe(window),
            services,
            runtime,
            audio: Arc::new(audio::Audio::default()),
            tx,
            rx,
            events,
            input,
            list_focus,
            source_focus,
            book_search,
            translation_input,
            word,
            phonetic,
            definition,
            examples,
            api_key,
            dict_prompt,
            trans_prompt,
            manual_host,
            quiz_count,
            font,
            font_select,
            scale_slider,
            prefs,
            prefs_path,
            resize_save_task: None,
            resize_save_pending: false,
            page: 0,
            page_scroll: ScrollHandle::new(),
            nav: Navigation {
                source,
                ..Default::default()
            },
            serial: 0,
            latest: HashMap::new(),
            lookup_keys: HashMap::new(),
            inference_settings,
            deleting_id: None,
            pending: HashSet::new(),
            file_changes_book: false,
            #[cfg(test)]
            service_fixtures: HashMap::new(),
            status: String::new(),
            error: String::new(),
            request_errors: HashMap::new(),
            download_model: String::new(),
            download_error: None,
            suggestions: vec![],
            suggestion_index: None,
            selected_word: String::new(),
            last_sync_poll: std::time::Instant::now(),
            dictionary_ready,
            book: vec![],
            book_generation: 0,
            book_detail_open: false,
            book_opened_by_click: None,
            selected: None,
            edit_id: None,
            editing: false,
            edit_version: None,
            edit_original: Value::Null,
            saving_draft: None,
            pending_lookup: None,
            lookup_needs_refresh: false,
            dirty: false,
            delete_confirm: None,
            leave_page: None,
            graph: Value::Null,
            graph_history: vec![],
            graph_open: false,
            mnemonic: Value::Null,
            translation: Value::Null,
            llm: Value::Null,
            progress: HashMap::new(),
            sync: Value::Null,
            pair: Value::Null,
            pair_asset: None,
            conflicts: vec![],
            book_status: Value::Null,
            section: 0,
            expanded_content: HashSet::new(),
            book_tools: false,
            settings_tab: 0,
            quiz_queue: vec![],
            quiz_index: 0,
            question: Value::Null,
            choice: None,
            wrong: vec![],
            quiz_finished: false,
            cache,
            cache_tx,
            _subscriptions: subscriptions,
        };
        this.send("llm", "llm_status", json!({}), Duration::ZERO, cx);
        this.send("sync", "lan_sync_status", json!({}), Duration::ZERO, cx);
        this.refresh_book(cx);
        this.send("restore", "restore_services", json!({}), Duration::ZERO, cx);
        this.persist(cx);
        this.recover_draft(window, cx);
        diagnostics::event("Native controls ready");
        this
    }
    fn persist(&mut self, cx: &mut Context<Self>) {
        if self.cache.len() > self.prefs.cache_limit {
            self.cache.trim(self.prefs.cache_limit);
            let _ = self.cache_tx.send(self.cache.snapshot());
        }
        let next = inference_settings(&self.prefs);
        let previous = std::mem::replace(&mut self.inference_settings, next.clone());
        let model_changed = previous[0] != next[0];
        if model_changed || previous[1] != next[1] {
            self.invalidate("lookup-1");
            if self.nav.source == 1 {
                self.nav.result = Value::Null;
                self.lookup_needs_refresh = !self.nav.query.is_empty();
            }
        }
        if model_changed || previous[2] != next[2] {
            self.invalidate("translation");
            self.translation = Value::Null;
        }
        if model_changed {
            self.invalidate("mnemonic");
            self.mnemonic = Value::Null;
        }
        if previous[3] != next[3] {
            self.invalidate("lookup-4");
            if self.nav.source == 4 {
                self.nav.result = Value::Null;
                self.lookup_needs_refresh = !self.nav.query.is_empty();
            }
        }
        if previous[4] != next[4] {
            for source in 0..5 {
                if !self.prefs.enabled_sources.contains(&source) {
                    self.invalidate(&format!("lookup-{source}"));
                }
            }
            self.lookup_needs_refresh = !self.nav.query.is_empty();
        }
        if !self.prefs.suggestions {
            self.dismiss_suggestions();
        }
        match self.prefs.save(&self.prefs_path) {
            Ok(()) => self.resize_save_pending = false,
            Err(e) => self.error = format!("设置保存失败：{e}"),
        }
        cx.notify();
    }
    fn flush_resize_preferences(&mut self, cx: &mut Context<Self>) {
        if !self.resize_save_pending {
            return;
        }
        match self.prefs.save(&self.prefs_path) {
            Ok(()) => self.resize_save_pending = false,
            Err(e) => {
                self.error = format!("设置保存失败：{e}");
                cx.notify();
            }
        }
    }
    fn dismiss_suggestions(&mut self) {
        self.suggestions.clear();
        self.suggestion_index = None;
        self.invalidate("suggest");
    }
    fn invalidate(&mut self, key: &str) {
        self.serial += 1;
        self.latest.insert(key.into(), self.serial);
        self.pending.remove(key);
        self.request_errors.remove(key);
    }
    fn send(
        &mut self,
        key: &str,
        command: &str,
        args: Value,
        delay: Duration,
        cx: &mut Context<Self>,
    ) {
        if self.file_changes_book && matches!(key, "save" | "add" | "delete" | "selected-lookup") {
            self.error = "正在切换生词本，请稍候。".into();
            cx.notify();
            return;
        }
        self.serial += 1;
        let id = self.serial;
        if key == "download" {
            self.download_model = args["modelId"].as_str().unwrap_or_default().to_owned();
            self.download_error = None;
        }
        if key == "delete" {
            self.deleting_id = args["id"].as_i64();
        }
        self.latest.insert(key.into(), id);
        self.pending.insert(key.into());
        self.request_errors.remove(key);
        #[cfg(test)]
        if let Some(value) = self.service_fixtures.get(command) {
            self.tx
                .send((key.to_owned(), id, Ok(value.clone())))
                .unwrap();
            cx.notify();
            return;
        }
        let tx = self.tx.clone();
        let app = self.services.clone();
        let key = key.to_owned();
        let command = command.to_owned();
        self.runtime.spawn(async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let reply = dispatch::invoke(&app, &command, args).await;
            let _ = tx.send((key, id, reply));
        });
        cx.notify();
    }
    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Ok((key, id, reply)) = self.rx.try_recv() {
            let requested_cache_key = self.lookup_keys.remove(&id);
            if self.latest.get(&key) != Some(&id) {
                continue;
            }
            self.pending.remove(&key);
            if key.starts_with("lookup-") {
                match reply {
                    Ok(value) => {
                        self.request_errors.remove(&key);
                        if let Some(request) = requested_cache_key {
                            self.cache.insert(
                                request.cache_key,
                                value.clone(),
                                self.prefs.cache_limit,
                            );
                            if request.query == self.nav.query && request.source == self.nav.source
                            {
                                self.nav.result = value;
                                self.section = 0;
                            }
                            if request.source == 0 {
                                self.dictionary_ready = true;
                            }
                            let _ = self.cache_tx.send(self.cache.snapshot());
                        }
                    }
                    Err(e) => {
                        self.request_errors.insert(key, e);
                    }
                }
                cx.notify();
                continue;
            }
            match reply {
                Err(e) if key == "download" => {
                    self.download_error = Some(download_error::DownloadError::new(e));
                    self.show_download_error(window, cx);
                    self.send("llm", "llm_status", json!({}), Duration::ZERO, cx);
                }
                Err(e) => {
                    if key == "files" {
                        self.file_changes_book = false;
                    }
                    self.request_errors.insert(key.clone(), e);
                }
                Ok(value) => {
                    self.request_errors.remove(&key);
                    match key.as_str() {
                        "lookup" => {
                            self.nav.result = value;
                            self.section = 0;
                        }
                        "suggest" => {
                            self.suggestions = value["suggestions"]
                                .as_array()
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|v| v.as_str().map(str::to_owned))
                                        .collect()
                                })
                                .unwrap_or_default()
                        }
                        "book" => {
                            self.book = value.as_array().cloned().unwrap_or_default();
                            if !self.book.iter().any(|e| e["id"].as_i64() == self.selected) {
                                self.selected = self.book.first().and_then(|e| e["id"].as_i64());
                            }
                        }
                        "save" => {
                            if let Some(sent) =
                                self.saving_draft.as_ref().filter(|s| s["id"].is_null())
                            {
                                let same =
                                    ["word", "phonetic", "definitionMarkdown", "examplesMarkdown"]
                                        .iter()
                                        .all(|key| {
                                            string(sent, key).trim() == string(&value, key).trim()
                                        });
                                if !same {
                                    self.saving_draft = None;
                                    self.request_errors.insert(
                                        "save".into(),
                                        "该单词已存在，当前草稿已保留，请修改词名或合并到原笔记。"
                                            .into(),
                                    );
                                    cx.notify();
                                    continue;
                                }
                            }
                            let sent = self.saving_draft.take();
                            let unchanged =
                                sent.as_ref().is_some_and(|draft| *draft == self.draft(cx));
                            self.selected = value["id"].as_i64();
                            self.edit_id = self.selected;
                            self.edit_version = value["syncVersion"].as_str().map(str::to_owned);
                            if let Some(mut original) = sent {
                                original["id"] = value["id"].clone();
                                self.edit_original = original;
                            }
                            if unchanged {
                                self.editing = false;
                                self.dirty = false;
                                self.status = "内容已保存".into();
                            } else {
                                self.editing = true;
                                self.dirty = self.draft(cx) != self.edit_original;
                                self.status.clear();
                            }
                            self.refresh_book(cx);
                        }
                        "add" => {
                            self.status.clear();
                            self.refresh_book(cx);
                        }
                        "selected-lookup" => {
                            let first = value["entries"]
                                .as_array()
                                .and_then(|a| a.first())
                                .cloned()
                                .unwrap_or(Value::Null);
                            let exact =
                                string(&first, "word").eq_ignore_ascii_case(&self.selected_word);
                            let first = if exact { first } else { Value::Null };
                            let word = self.selected_word.clone();
                            self.send("add","add_vocabulary_entry",json!({"entry":{"word":word,"phonetic":string(&first,"phonetic"),"definitionMarkdown":format!("## 释义\n\n{}\n\n{}",string(&first,"translation"),string(&first,"definition")),"examplesMarkdown":""}}),Duration::ZERO,cx);
                        }
                        "delete" => {
                            self.delete_confirm = None;
                            if self.selected == self.deleting_id {
                                self.book_detail_open = false;
                            }
                            if self.edit_id == self.deleting_id {
                                self.editing = false;
                                self.dirty = false;
                            }
                            self.deleting_id = None;
                            self.refresh_book(cx);
                        }
                        "files" => {
                            if self.file_changes_book {
                                self.book_generation += 1;
                                self.book.clear();
                                self.book_detail_open = false;
                                self.editing = false;
                                self.dirty = false;
                                self.selected = None;
                                self.edit_id = None;
                                self.edit_version = None;
                                self.edit_original = Value::Null;
                                self.saving_draft = None;
                                self.delete_confirm = None;
                                self.quiz_queue.clear();
                                self.quiz_index = 0;
                                self.quiz_finished = false;
                                self.choice = None;
                                self.invalidate("question");
                                self.question = Value::Null;
                                self.wrong.clear();
                                self.pair = Value::Null;
                                self.pair_asset = None;
                                self.conflicts.clear();
                                self.invalidate("conflicts");
                                self.invalidate("pair");
                                for input in
                                    [&self.word, &self.phonetic, &self.definition, &self.examples]
                                {
                                    input.update(cx, |s, cx| s.set_value("", window, cx));
                                }
                                self.backup_draft(cx);
                            }
                            self.file_changes_book = false;
                            self.book_status = value;
                            self.refresh_book(cx);
                            self.send("sync", "lan_sync_status", json!({}), Duration::ZERO, cx);
                        }
                        "book-status" => self.book_status = value,
                        "graph" => self.graph = value,
                        "mnemonic" => self.mnemonic = value,
                        "translation" => self.translation = value,
                        "llm" => {
                            self.llm = value;
                            let models = self.llm["models"].as_array().cloned().unwrap_or_default();
                            if models.iter().any(|m| {
                                m["modelId"] == self.download_model && m["installed"] == true
                            }) {
                                self.download_error = None;
                            }
                            if !models.iter().any(|m| {
                                m["modelId"] == MODELS[self.prefs.model] && m["installed"] == true
                            }) {
                                if let Some(index) = MODELS.iter().position(|id| {
                                    models
                                        .iter()
                                        .any(|m| m["modelId"] == *id && m["installed"] == true)
                                }) {
                                    self.prefs.model = index;
                                    self.persist(cx);
                                }
                            }
                        }
                        "download" | "remove-model" | "prepare" => {
                            self.send("llm", "llm_status", json!({}), Duration::ZERO, cx)
                        }
                        "sync" => self.sync = value,
                        "restore" => {
                            self.send("sync", "lan_sync_status", json!({}), Duration::ZERO, cx)
                        }
                        "toggle-sync" | "revoke" | "resolve" => {
                            self.send("sync", "lan_sync_status", json!({}), Duration::ZERO, cx);
                            self.send(
                                "conflicts",
                                "lan_sync_conflicts",
                                json!({}),
                                Duration::ZERO,
                                cx,
                            );
                            self.pair = Value::Null;
                            self.refresh_book(cx);
                        }
                        "pair" => {
                            let path = self.prefs_path.with_file_name("gpui-pairing.svg");
                            match std::fs::write(path, string(&value, "svg")) {
                                Ok(()) => self.pair_asset = Some(format!("pairing-{id}.svg")),
                                Err(e) => {
                                    self.request_errors
                                        .insert("pair".into(), format!("二维码显示失败：{e}"));
                                }
                            }
                            self.pair = value;
                        }
                        "conflicts" => {
                            self.conflicts = value.as_array().cloned().unwrap_or_default()
                        }
                        "question" => {
                            self.question = value;
                            self.choice = None;
                        }
                        _ => {}
                    }
                }
            }
            cx.notify();
        }
        // Broadcasts include partial model download and streamed inference updates.
        loop {
            match self.events.try_recv() {
                Ok((name, value)) => {
                    match name.as_str() {
                        "cache-write-error" => {
                            self.request_errors.insert(
                                "cache-write".into(),
                                value.as_str().unwrap_or("查询缓存保存失败").to_owned(),
                            );
                        }
                        "llm-download-progress" => {
                            self.progress.insert(string(&value, "modelId"), value);
                        }
                        "llm-stream-update" => {
                            let request = string(&value, "requestId");
                            let key = format!("lookup-{}", self.nav.source);
                            if self.pending.contains(&key)
                                && request
                                    == format!("{key}-{}", self.latest.get(&key).unwrap_or(&0))
                            {
                                self.nav.result =
                                    json!({"word":self.nav.query,"content":value["content"]});
                            }
                            if self.pending.contains("translation")
                                && request
                                    == format!(
                                        "translation-{}",
                                        self.latest.get("translation").unwrap_or(&0)
                                    )
                            {
                                self.translation = json!({"translation":value["content"]});
                            }
                        }
                        "vocabulary-synced" => {
                            self.refresh_book(cx);
                            self.send(
                                "conflicts",
                                "lan_sync_conflicts",
                                json!({}),
                                Duration::ZERO,
                                cx,
                            );
                        }
                        _ => {}
                    }
                    cx.notify();
                }
                Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {
                    self.refresh_book(cx);
                }
                Err(_) => break,
            }
        }
        if self.last_sync_poll.elapsed() >= Duration::from_secs(4)
            && self.sync["enabled"].as_bool().unwrap_or(false)
        {
            self.last_sync_poll = std::time::Instant::now();
            if !self.pending.contains("sync") {
                self.send("sync", "lan_sync_status", json!({}), Duration::ZERO, cx);
            }
            if self.page == 3 && !self.pending.contains("conflicts") {
                self.send(
                    "conflicts",
                    "lan_sync_conflicts",
                    json!({}),
                    Duration::ZERO,
                    cx,
                );
            }
        }
        let _ = window;
    }
    #[cfg(test)]
    fn cache_key(&self) -> String {
        self.cache_key_for(self.nav.source)
    }
    fn cache_key_for(&self, source: usize) -> String {
        json!([
            self.nav.query,
            source,
            if source == 1 {
                json!([self.prefs.model, self.prefs.dictionary_prompt])
            } else {
                Value::Null
            }
        ])
        .to_string()
    }
    fn invalidate_lookups(&mut self) {
        self.invalidate("lookup");
        for source in 0..5 {
            self.invalidate(&format!("lookup-{source}"));
        }
    }
    fn lookup_pending(&self) -> bool {
        self.pending
            .contains(&format!("lookup-{}", self.nav.source))
    }
    fn request_source(&mut self, source: usize, cx: &mut Context<Self>) {
        let key = format!("lookup-{source}");
        let id = self.serial + 1;
        let query = self.nav.query.clone();
        self.lookup_keys.insert(
            id,
            LookupRequest {
                cache_key: self.cache_key_for(source),
                query: query.clone(),
                source,
            },
        );
        let model = MODELS[self.prefs.model];
        match source {
            0=>self.send(&key,"lookup_local",json!({"query":query}),Duration::ZERO,cx),
            1=>self.send(&key,"lookup_llm",json!({"query":query,"modelId":model,"systemPrompt":self.prefs.dictionary_prompt,"requestId":format!("{key}-{id}")}),Duration::ZERO,cx),
            _=>self.send(&key,"lookup_online",json!({"query":query,"provider":SOURCES[source],"apiKey":self.prefs.api_key}),Duration::ZERO,cx),
        }
    }
    fn lookup(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value().trim().to_owned();
        self.nav.history.clear();
        self.graph_history.clear();
        self.submit_query(query, cx);
    }
    fn submit_query(&mut self, query: String, cx: &mut Context<Self>) {
        self.page_scroll.set_offset(point(px(0.), px(0.)));
        if query.is_empty() {
            self.invalidate_lookups();
            self.invalidate("suggest");
            self.invalidate("graph");
            self.invalidate("mnemonic");
            self.nav.query.clear();
            self.nav.result = Value::Null;
            self.graph = Value::Null;
            self.mnemonic = Value::Null;
            self.graph_open = false;
            self.suggestions.clear();
            self.suggestion_index = None;
            self.error.clear();
            cx.notify();
            return;
        }
        self.invalidate_lookups();
        self.invalidate("suggest");
        self.invalidate("graph");
        self.invalidate("mnemonic");
        self.nav.query = query;
        self.expanded_content.clear();
        self.suggestions.clear();
        self.suggestion_index = None;
        self.error.clear();
        self.graph = Value::Null;
        self.mnemonic = Value::Null;
        self.nav.result = Value::Null;
        self.graph_open = self.nav.query.len() >= 2
            && self.nav.query.len() <= 40
            && self.nav.query.bytes().all(|b| b.is_ascii_alphabetic());
        self.lookup_needs_refresh = false;
        for source in self.prefs.enabled_sources.clone() {
            if source == 1 && source != self.nav.source {
                continue;
            }
            if let Some(result) = self.cache.get(&self.cache_key_for(source)) {
                if source == self.nav.source {
                    self.nav.result = result;
                }
            } else {
                self.request_source(source, cx);
            }
        }
        if self.graph_open {
            self.send(
                "graph",
                "lookup_word_graph",
                json!({"query":self.nav.query}),
                Duration::ZERO,
                cx,
            );
        }
        cx.notify();
    }
    fn select_source(&mut self, source: usize, cx: &mut Context<Self>) {
        self.nav.source = source;
        self.section = 0;
        self.nav.result = Value::Null;
        if let Some(result) = self.cache.get(&self.cache_key_for(source)) {
            self.nav.result = result;
        } else if !self.pending.contains(&format!("lookup-{source}")) && !self.nav.query.is_empty()
        {
            self.request_source(source, cx);
        }
        cx.notify();
    }
    fn navigate(&mut self, page: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_lookup = None;
        if self.pending.contains("save") || self.file_changes_book {
            self.error = "正在保存，请稍候。".into();
            cx.notify();
            return;
        }
        if self.editing && self.dirty {
            self.leave_page = Some(page);
            cx.notify();
            return;
        }
        if self.page == 2 && (page != 2 || self.book_detail_open) {
            self.editing = false;
            self.dirty = false;
        }
        if self.page != page {
            self.page_scroll.set_offset(point(px(0.), px(0.)));
        }
        self.page = page;
        if page == 2 {
            self.book_detail_open = false;
            self.book_opened_by_click = None;
            self.editing = false;
            self.page_scroll.set_offset(point(px(0.), px(0.)));
        }
        if page == 0 && self.lookup_needs_refresh && !self.nav.query.is_empty() {
            self.submit_query(self.nav.query.clone(), cx);
        }
        self.error.clear();
        self.status.clear();
        self.delete_confirm = None;
        if page == 2 || page == 4 {
            self.book_search
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.refresh_book(cx);
        }
        if page == 3 {
            self.send("llm", "llm_status", json!({}), Duration::ZERO, cx);
            self.send("sync", "lan_sync_status", json!({}), Duration::ZERO, cx);
            self.send(
                "conflicts",
                "lan_sync_conflicts",
                json!({}),
                Duration::ZERO,
                cx,
            );
            self.send(
                "book-status",
                "vocabulary_book_status",
                json!({}),
                Duration::ZERO,
                cx,
            );
        }
        cx.notify();
    }
    fn refresh_book(&mut self, cx: &mut Context<Self>) {
        self.send(
            "book",
            "list_vocabulary_entries",
            json!({"search":null}),
            Duration::ZERO,
            cx,
        );
    }
    fn selected_entry(&self) -> Value {
        self.book
            .iter()
            .find(|e| e["id"].as_i64() == self.selected)
            .cloned()
            .unwrap_or(Value::Null)
    }
    fn edit(&mut self, entry: Value, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.contains("save") || self.file_changes_book || self.editing && self.dirty {
            self.error = "请先保存或取消当前编辑。".into();
            cx.notify();
            return;
        }
        self.selected = entry["id"].as_i64();
        self.edit_id = self.selected;
        self.edit_version = entry["syncVersion"].as_str().map(str::to_owned);
        for (input, key) in [
            (&self.word, "word"),
            (&self.phonetic, "phonetic"),
            (&self.definition, "definitionMarkdown"),
            (&self.examples, "examplesMarkdown"),
        ] {
            input.update(cx, |s, cx| s.set_value(string(&entry, key), window, cx));
        }
        self.word.update(cx, |state, cx| state.focus(window, cx));
        self.editing = true;
        self.book_detail_open = true;
        self.book_opened_by_click = None;
        self.edit_original = self.draft(cx);
        self.dirty = false;
        self.delete_confirm = None;
        self.status.clear();
        cx.notify();
    }
    fn move_source(&mut self, source: usize, target: usize, cx: &mut Context<Self>) {
        if source == target {
            return;
        }
        if let (Some(from), Some(to)) = (
            self.prefs.source_order.iter().position(|s| *s == source),
            self.prefs.source_order.iter().position(|s| *s == target),
        ) {
            self.prefs.source_order.remove(from);
            self.prefs.source_order.insert(to, source);
            self.persist(cx);
        }
    }
    fn drop_source(&mut self, source: usize, target: usize, cx: &mut Context<Self>) {
        if source == target {
            return;
        }
        self.prefs.source_order.retain(|s| *s != source);
        let index = self
            .prefs
            .source_order
            .iter()
            .position(|s| *s == target)
            .unwrap_or(0);
        self.prefs.source_order.insert(index, source);
        self.persist(cx);
    }
    fn draft(&self, cx: &App) -> Value {
        json!({"id":self.edit_id,"word":self.word.read(cx).value().to_string(),"phonetic":self.phonetic.read(cx).value().to_string(),"definitionMarkdown":self.definition.read(cx).value().to_string(),"examplesMarkdown":self.examples.read(cx).value().to_string()})
    }

    fn recovery_path(&self) -> PathBuf {
        self.prefs_path.with_file_name("gpui-note-draft.json")
    }
    fn backup_draft(&self, cx: &App) {
        let path = self.recovery_path();
        if self.editing && (self.dirty || self.pending.contains("save")) {
            let snapshot = json!({"draft":self.draft(cx),"original":self.edit_original,"expectedVersion":self.edit_version});
            let staging = path.with_extension("json.tmp");
            if std::fs::write(&staging, snapshot.to_string()).is_ok() {
                let _ = std::fs::rename(staging, path);
            }
        } else {
            let _ = std::fs::remove_file(path);
        }
    }
    fn recover_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snapshot) = std::fs::read(self.recovery_path())
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            return;
        };
        if !snapshot["draft"].is_object() {
            return;
        }
        let mut draft = snapshot["draft"].clone();
        draft["syncVersion"] = snapshot["expectedVersion"].clone();
        self.edit(draft, window, cx);
        self.page = 2;
        self.edit_original = snapshot["original"].clone();
        self.dirty = true;
        self.status = "已恢复上次未保存的草稿".into();
    }
    fn discard_and_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = false;
        self.dirty = false;
        let page = self.leave_page.take();
        if let Some(word) = self.pending_lookup.take() {
            self.lookup_selection(word, window, cx);
        } else if let Some(page) = page {
            self.navigate(page, window, cx);
        }
        cx.notify();
    }
    fn request_delete(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.pending.contains("save") || self.file_changes_book || self.editing && self.dirty {
            self.error = "请先保存或取消当前编辑。".into();
        } else {
            self.delete_confirm = Some(id);
            self.page_scroll.set_offset(point(px(0.), px(0.)));
        }
        cx.notify();
    }
    fn save_entry(&mut self, cx: &mut Context<Self>) {
        if !self.editing || self.pending.contains("save") || self.file_changes_book {
            return;
        }
        let value = self.draft(cx);
        self.saving_draft = Some(value.clone());
        self.send(
            "save",
            if self.edit_id.is_some() {
                "save_vocabulary_entry"
            } else {
                "add_vocabulary_entry"
            },
            json!({"entry":value,"expectedVersion":self.edit_version}),
            Duration::ZERO,
            cx,
        );
    }
    fn add_lookup_result(&mut self, value: Value, cx: &mut Context<Self>) {
        if self.file_changes_book {
            return;
        }
        let result = &value;
        let entry = result["entries"]
            .as_array()
            .and_then(|a| a.first())
            .unwrap_or(result);
        let word = entry["word"].as_str().unwrap_or(&self.nav.query).to_owned();
        let definitions = if entry["translation"].is_string() {
            format!(
                "## 释义\n\n{}\n\n{}",
                string(entry, "translation"),
                string(entry, "definition")
            )
        } else if result["content"].is_string() {
            string(result, "content")
        } else {
            online_markdown(result, self.section)
        };
        let content = result["sections"]
            .as_array()
            .and_then(|s| s.get(self.section))
            .unwrap_or(result);
        let examples = content["examples"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|e| format!("- {}\n  {}", string(e, "english"), string(e, "translation")))
                    .collect::<Vec<_>>()
                    .join("\n\n")
            })
            .unwrap_or_default();
        self.send("add","add_vocabulary_entry",json!({"entry":{"id":null,"word":word,"phonetic":entry["phonetic"].as_str().or_else(||entry["pronunciation"].as_str()).unwrap_or(""),"definitionMarkdown":definitions,"examplesMarkdown":examples}}),Duration::ZERO,cx);
    }
    fn input_selection_menu(
        menu: gpui_component::menu::PopupMenu,
        raw: String,
        desktop: &WeakEntity<Self>,
        cx: &mut App,
    ) -> gpui_component::menu::PopupMenu {
        use gpui_component::menu::PopupMenuItem;
        let selected = raw
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .trim_matches(|c: char| {
                c.is_ascii_punctuation() || c.is_whitespace() || "“”‘’，。！？；：（）".contains(c)
            })
            .to_owned();
        if selected.is_empty() || selected.chars().count() > 120 {
            return menu;
        }
        let Some(view) = desktop.upgrade() else {
            return menu;
        };
        let labels = [
            view.read(cx).text("查询选中文字"),
            view.read(cx).text("加入生词本"),
        ];
        let lookup = desktop.clone();
        let add = desktop.clone();
        let word = selected.clone();
        menu.separator()
            .item(
                PopupMenuItem::new(labels[0].clone()).on_click(move |_, window, cx| {
                    let _ = lookup.update(cx, |this, cx| {
                        this.lookup_selection(word.clone(), window, cx)
                    });
                }),
            )
            .item(
                PopupMenuItem::new(labels[1].clone()).on_click(move |_, _, cx| {
                    let _ = add.update(cx, |this, cx| {
                        if this.file_changes_book {
                            return;
                        }
                        this.selected_word = selected.clone();
                        this.send(
                            "selected-lookup",
                            "lookup_local",
                            json!({"query":selected}),
                            Duration::ZERO,
                            cx,
                        );
                    });
                }),
            )
    }
    fn follow(&mut self, word: String, window: &mut Window, cx: &mut Context<Self>) {
        if word.trim().is_empty() || word.eq_ignore_ascii_case(&self.nav.query) {
            return;
        }
        // A streaming snapshot is incomplete and must be requested again on return.
        if self.lookup_pending() {
            self.nav.result = Value::Null;
        }
        self.graph_history.push(self.graph.clone());
        if self.graph_history.len() > 100 {
            self.graph_history.remove(0);
        }
        self.nav.follow(word.clone());
        self.input
            .update(cx, |s, cx| s.set_value(word.clone(), window, cx));
        self.submit_query(word, cx);
    }
    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.nav.history.is_empty() {
            return;
        }
        self.page_scroll.set_offset(point(px(0.), px(0.)));
        self.invalidate_lookups();
        self.invalidate("graph");
        self.invalidate("mnemonic");
        self.mnemonic = Value::Null;
        self.nav.back();
        self.section = 0;
        self.lookup_needs_refresh = false;
        if !self.prefs.enabled_sources.contains(&self.nav.source) {
            self.nav.source = self.prefs.enabled_sources[0];
            self.nav.result = Value::Null;
        }
        // Only completed AI output under the current model/prompt is reusable.
        if self.nav.source == 1 || self.nav.result.is_null() {
            self.nav.result = self
                .cache
                .get(&self.cache_key_for(self.nav.source))
                .unwrap_or(Value::Null);
            if self.nav.result.is_null() && !self.nav.query.is_empty() {
                self.request_source(self.nav.source, cx);
            }
        }
        self.graph = self.graph_history.pop().unwrap_or(Value::Null);
        self.graph_open = !self.graph.is_null();
        self.input
            .update(cx, |s, cx| s.set_value(self.nav.query.clone(), window, cx));
        cx.notify();
    }
    fn start_quiz(&mut self, cx: &mut Context<Self>) {
        if !self.model_ready() || quiz_queue(&self.book, 1, || 0.).is_empty() {
            return;
        }

        let count = self
            .quiz_count
            .read(cx)
            .value()
            .parse::<usize>()
            .unwrap_or(10)
            .clamp(1, 50);
        self.prefs.quiz_count = count;
        self.persist(cx);
        let mut seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        self.quiz_queue = quiz_queue(&self.book, count, || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        });
        self.quiz_index = 0;
        self.wrong.clear();
        self.quiz_finished = false;
        self.next_question(cx);
    }
    fn next_question(&mut self, cx: &mut Context<Self>) {
        self.question = Value::Null;
        self.choice = None;
        if let Some(entry) = self.quiz_queue.get(self.quiz_index) {
            self.send(
                "question",
                "generate_vocabulary_quiz_question",
                json!({"entryId":entry["id"],"modelId":MODELS[self.prefs.model]}),
                Duration::ZERO,
                cx,
            );
        } else {
            self.quiz_finished = true;
            cx.notify();
        }
    }
    fn file_action(&mut self, command: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if ["files", "save", "add", "delete", "selected-lookup"]
            .iter()
            .any(|key| self.pending.contains(*key))
            || self.editing && self.dirty
        {
            self.error = "请先保存或取消当前编辑。".into();
            cx.notify();
            return;
        }
        if command == "import_vocabulary_book" {
            let answer = window.prompt(
                PromptLevel::Warning,
                &self.text("导入并替换当前生词本？"),
                Some(&self.text("当前内容会自动备份，选中的 SQLite 文件将替换当前内容。")),
                &[self.text("取消").as_str(), self.text("继续导入").as_str()],
                cx,
            );
            cx.spawn(async move |view, cx| {
                if answer.await == Ok(1) {
                    let _ = view.update(cx, |this, cx| this.pick_file(command, cx));
                }
            })
            .detach();
        } else {
            self.pick_file(command, cx);
        }
    }
    fn begin_file_operation(&mut self, command: &str, args: Value, cx: &mut Context<Self>) {
        // A picker may have remained open while a note was edited or saved.
        if ["files", "save", "add", "delete", "selected-lookup"]
            .iter()
            .any(|key| self.pending.contains(*key))
            || self.editing && self.dirty
        {
            self.error = "请先保存或取消当前编辑。".into();
            cx.notify();
            return;
        }
        self.file_changes_book = command != "export_vocabulary_book";
        self.send("files", command, args, Duration::ZERO, cx);
    }
    fn pick_file(&mut self, command: &'static str, cx: &mut Context<Self>) {
        let new_path = matches!(command, "export_vocabulary_book" | "move_vocabulary_book");
        if new_path {
            let prompt = cx.prompt_for_new_path(
                &self
                    .prefs_path
                    .parent()
                    .unwrap_or(std::path::Path::new("/")),
                Some("aurora-vocabulary.sqlite3"),
            );
            cx.spawn(async move |entity, cx| {
                if let Ok(Ok(Some(path))) = prompt.await {
                    let _ = entity.update(cx, |this, cx| {
                        this.begin_file_operation(command, json!({"destinationPath":path}), cx)
                    });
                }
            })
            .detach();
        } else {
            let prompt = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("选择 SQLite 生词本".into()),
            });
            cx.spawn(async move |entity, cx| {
                if let Ok(Ok(Some(paths))) = prompt.await {
                    if let Some(path) = paths.first() {
                        let _ = entity.update(cx, |this, cx| {
                            this.begin_file_operation(command, json!({"sourcePath":path}), cx)
                        });
                    }
                }
            })
            .detach();
        }
    }
    fn close_requested(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_resize_preferences(cx);
        if self.pending.contains("save") {
            self.error = "正在保存，请稍候。".into();
            cx.notify();
            return;
        }
        if !self.editing || !self.dirty {
            window.remove_window();
            return;
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            &self.text("笔记尚未保存"),
            Some(&self.text("关闭窗口将放弃当前草稿。")),
            &[
                self.text("继续编辑").as_str(),
                self.text("放弃并关闭").as_str(),
            ],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if answer.await == Ok(1) {
                let _ = view.update_in(cx, |this, window, _| {
                    this.dirty = false;
                    window.remove_window();
                });
            }
        })
        .detach();
    }
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = &event.keystroke.modifiers;
        if (modifiers.platform || modifiers.control) && key == "s" && self.editing {
            self.save_entry(cx);
            cx.stop_propagation();
            return;
        }
        if (modifiers.platform || modifiers.control)
            && key == "["
            && self.page == 0
            && !self.nav.history.is_empty()
        {
            self.back(window, cx);
            cx.stop_propagation();
            return;
        }
        if self.page == 2
            && !self.editing
            && self.list_focus.is_focused(window)
            && matches!(key, "delete" | "backspace")
        {
            if let Some(id) = self.selected {
                self.request_delete(id, cx);
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if self.page == 0
            && self.input.read(cx).focus_handle(cx).is_focused(window)
            && !self.suggestions.is_empty()
            && matches!(key, "down" | "up")
        {
            let n = self.suggestions.len();
            self.suggestion_index = Some(if key == "down" {
                self.suggestion_index.map(|i| (i + 1) % n).unwrap_or(0)
            } else {
                self.suggestion_index
                    .map(|i| (i + n - 1) % n)
                    .unwrap_or(n - 1)
            });
            cx.notify();
            cx.stop_propagation();
        }
        if key == "escape" || key == "tab" {
            self.dismiss_suggestions();
            self.delete_confirm = None;
            cx.notify();
        }
    }
    fn lookup_selection(&mut self, word: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.contains("save") {
            self.error = "正在保存，请稍候。".into();
            cx.notify();
            return;
        }
        if self.editing && self.dirty {
            self.pending_lookup = Some(word);
            self.leave_page = Some(0);
            cx.notify();
            return;
        }
        self.navigate(0, window, cx);
        self.input.update(cx, |s, cx| s.set_value(word, window, cx));
        self.lookup(cx);
    }
    fn refresh_locale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut fonts = cx.text_system().all_font_names();
        fonts.retain(|name| name != &Preferences::default().font);
        fonts.insert(
            0,
            aurora_gpui::locale::text(&self.prefs.language, "系统默认"),
        );
        let label = font_label(&self.prefs);
        if !fonts.contains(&label) {
            fonts.push(label.clone());
        }
        self.font_select.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(fonts), window, cx);
            s.set_selected_value(&label, window, cx);
        });
        gpui_component::set_locale(if self.prefs.language == "en" {
            "en"
        } else {
            "zh-CN"
        });
        for (input, hint) in [
            (&self.input, "输入英文查中文，输入中文查英文"),
            (&self.book_search, "搜索生词或内容"),
            (&self.translation_input, "输入需要翻译的中文或英文文本"),
            (&self.quiz_count, "每次题数 1–50"),
            (&self.word, "单词"),
            (&self.phonetic, "音标"),
            (&self.dict_prompt, "查词系统提示词"),
            (&self.trans_prompt, "翻译系统提示词"),
            (&self.manual_host, "电脑局域网地址（可选）"),
            (&self.font, "系统字体名称"),
        ] {
            input.update(cx, |s, cx| {
                s.set_placeholder(
                    aurora_gpui::locale::text(&self.prefs.language, hint),
                    window,
                    cx,
                )
            });
        }
        cx.notify();
    }
    fn reset_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let width = self.prefs.width;
        let height = self.prefs.height;
        self.prefs = Preferences {
            width,
            height,
            ..Default::default()
        };
        self.nav.source = 0;
        for (input, value) in [
            (&self.api_key, self.prefs.api_key.clone()),
            (&self.dict_prompt, self.prefs.dictionary_prompt.clone()),
            (&self.trans_prompt, self.prefs.translation_prompt.clone()),
            (&self.font, self.prefs.font.clone()),
            (&self.quiz_count, self.prefs.quiz_count.to_string()),
        ] {
            input.update(cx, |s, cx| s.set_value(value, window, cx));
        }
        self.font_select.update(cx, |s, cx| {
            s.set_selected_value(&font_label(&self.prefs), window, cx)
        });
        self.scale_slider
            .update(cx, |s, cx| s.set_value(self.prefs.scale, window, cx));
        self.refresh_locale(window, cx);
        configure_theme(&self.prefs, Some(window), cx);
        self.persist(cx);
    }
    fn apply_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.api_key = self.api_key.read(cx).value().to_string();
        self.prefs.dictionary_prompt = self.dict_prompt.read(cx).value().to_string();
        self.prefs.translation_prompt = self.trans_prompt.read(cx).value().to_string();
        self.prefs.font = self.font.read(cx).value().to_string();
        if self.prefs.font.trim().is_empty() {
            self.prefs.font = Preferences::default().font;
        }
        configure_theme(&self.prefs, Some(window), cx);
        self.persist(cx);
        self.status = "设置已保存".into();
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        if self.resize_save_pending {
            let _ = self.prefs.save(&self.prefs_path);
        }
        self.audio.cancel();
        if !self.dirty {
            let _ = std::fs::remove_file(self.recovery_path());
        }
    }
}
fn font_label(prefs: &Preferences) -> String {
    if prefs.font == Preferences::default().font {
        aurora_gpui::locale::text(&prefs.language, "系统默认")
    } else {
        prefs.font.clone()
    }
}
fn inference_settings(prefs: &Preferences) -> Value {
    json!([
        prefs.model,
        prefs.dictionary_prompt,
        prefs.translation_prompt,
        prefs.api_key,
        prefs.enabled_sources
    ])
}
fn configure_theme(prefs: &Preferences, window: Option<&mut Window>, cx: &mut App) {
    Theme::change(
        if prefs.dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        window,
        cx,
    );
    gpui_component::set_locale(if prefs.language == "en" {
        "en"
    } else {
        "zh-CN"
    });
    let theme = Theme::global_mut(cx);
    theme.colors.primary = rgb(prefs.accent()).into();
    theme.colors.primary_foreground = rgb(if prefs.dark { 0x102830 } else { 0xffffff }).into();
    let ink: Hsla = rgb(if prefs.dark { 0xe6f6f4 } else { 0x16383e }).into();
    let muted: Hsla = rgb(if prefs.dark { 0xadc5cb } else { 0x536d73 }).into();
    let surface: Hsla = rgb(if prefs.dark { 0x18303b } else { 0xffffff }).into();
    let accent: Hsla = rgb(prefs.accent()).into();
    theme.colors.primary_hover = rgb(if prefs.dark { 0x7dcadb } else { 0x0c666e }).into();
    theme.colors.primary_active = theme.colors.primary_hover;
    theme.colors.foreground = ink;
    theme.colors.secondary_foreground = ink;
    theme.colors.secondary = surface.alpha(0.6);
    theme.colors.secondary_hover = surface.alpha(0.95);
    theme.colors.secondary_active = accent.alpha(0.15);
    theme.colors.muted_foreground = muted;
    theme.colors.border = ink.alpha(0.11);
    theme.colors.input = ink.alpha(0.11);
    theme.colors.background = surface;
    theme.colors.popover = surface;
    theme.colors.popover_foreground = ink;
    theme.colors.accent = accent.alpha(0.11);
    theme.colors.accent_foreground = ink;
    theme.colors.ring = accent.alpha(0.38);
    theme.colors.link = accent;
    theme.colors.caret = accent;
    theme.colors.selection = accent.alpha(0.2);
    theme.colors.list = surface;
    theme.colors.slider_bar = accent;
    theme.colors.slider_thumb = surface;
    theme.colors.list_hover = accent.alpha(0.08);
    theme.colors.list_active = accent.alpha(0.11);
    theme.colors.list_active_border = accent.alpha(0.23);
    theme.colors.title_bar = rgb(if prefs.dark { 0x152d36 } else { 0xf4faf9 }).into();
    theme.colors.title_bar_border = if prefs.dark {
        Hsla::from(rgb(0xadd5d6)).alpha(0.16)
    } else {
        ink.alpha(0.09)
    };
    theme.colors.window_border = if prefs.dark {
        Hsla::from(rgb(0xadd5d6)).alpha(0.20)
    } else {
        ink.alpha(0.14)
    };
    theme.font_size = px(15. * prefs.scale);
    theme.font_family = prefs.font.clone().into();
    theme.radius = px(8.);
    theme.shadow = false;
}
fn string(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}
fn online_markdown(value: &Value, section: usize) -> String {
    let content = value["sections"]
        .as_array()
        .and_then(|s| s.get(section))
        .unwrap_or(value);
    let mut lines = vec![];
    if let Some(senses) = content["senses"].as_array() {
        for sense in senses {
            lines.push(format!("***{}***", string(sense, "partOfSpeech")));
            if let Some(defs) = sense["definitions"].as_array() {
                for item in defs {
                    if let Some(text) = item.as_str() {
                        lines.push(format!("- {text}"));
                    }
                }
            }
        }
    };
    if let Some(examples) = content["examples"].as_array() {
        if !examples.is_empty() {
            lines.push("### 例句".into());
        }
        for e in examples {
            lines.push(format!(
                "{}\n\n{}",
                string(e, "english"),
                string(e, "translation")
            ));
        }
    }
    if let Some(phrases) = content["phrases"].as_array() {
        if !phrases.is_empty() {
            lines.push("### 短语".into());
        }
        for p in phrases {
            lines.push(format!(
                "- **{}** {}",
                string(p, "term"),
                string(p, "translation")
            ));
        }
    }
    lines.join("\n\n")
}
fn resource_root() -> PathBuf {
    if let Some(path) = std::env::var_os("AURORA_RESOURCES") {
        return PathBuf::from(path);
    }
    let executable = std::env::current_exe().unwrap_or_default();
    let directory = executable.parent().unwrap_or(std::path::Path::new("."));
    #[allow(unused_mut)] // Development adds the source-tree resource fallback below.
    let mut candidates = vec![
        directory.to_owned(),
        directory.join("../Resources"),
        directory.join("../lib/aurora-dict"),
        directory.join("../share/aurora-dict"),
        PathBuf::from("/usr/lib/aurora-dict"),
        PathBuf::from("/usr/share/aurora-dict"),
    ];
    #[cfg(debug_assertions)]
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
    candidates
        .into_iter()
        .find(|path| path.join("resources/ecdict-sqlite-28.zip").is_file())
        .unwrap_or_else(|| directory.to_owned())
}
fn main() {
    diagnostics::init();
    let resources = resource_root();
    let data = std::env::var_os("AURORA_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            directories::BaseDirs::new()
                .expect("home directory")
                .data_dir()
                .join("com.aurora.dictionary")
        });
    let prefs_path = data.join("gpui-preferences.json");
    let assets = assets::Assets { data: data.clone() };
    diagnostics::event("Preparing native services");
    let services = AppHandle::new(data, resources).expect("desktop services");
    let reopened_services = services.clone();
    let reopened_prefs = prefs_path.clone();
    diagnostics::event("Initializing native platform");
    let application = Application::new().with_assets(assets);
    application.on_reopen(move |cx| {
        if let Some(window) = cx.windows().first().copied() {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        } else {
            open_desktop(reopened_services.clone(), reopened_prefs.clone(), cx);
        }
    });
    application.run(move |cx| {
        gpui_component::init(cx);
        cx.set_global(ServiceRuntime(Arc::new(
            tokio::runtime::Runtime::new().expect("service runtime"),
        )));
        cx.bind_keys([KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-q"
            } else {
                "ctrl-q"
            },
            Quit,
            None,
        )]);
        cx.on_action(|_: &Quit, cx| request_quit(cx));
        cx.on_app_quit(|cx| {
            if let Some(view) = cx.try_global::<ActiveDesktop>().map(|v| v.0.clone()) {
                let _ = view.update(cx, |this, cx| this.backup_draft(cx));
            }
            async {}
        })
        .detach();
        cx.on_window_closed(|cx| {
            if !cfg!(target_os = "macos") && cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.set_menus(vec![Menu {
            name: "Aurora Dict".into(),
            items: vec![MenuItem::action("Quit Aurora Dict", Quit)],
        }]);
        open_desktop(services, prefs_path, cx);
        cx.activate(true);
    });
}
fn request_quit(cx: &mut App) {
    // An action may be dispatched while its window is borrowed for input.
    cx.defer(confirm_quit);
}
fn confirm_quit(cx: &mut App) {
    let view = cx.try_global::<ActiveDesktop>().map(|v| v.0.clone());
    let Some(view) = view else {
        cx.quit();
        return;
    };
    let state = view
        .update(cx, |this, cx| {
            this.flush_resize_preferences(cx);
            if this.pending.contains("save") {
                this.error = "正在保存，请稍候。".into();
                cx.notify();
                return 2;
            }
            if this.editing && this.dirty {
                1
            } else {
                0
            }
        })
        .unwrap_or(0);
    if state == 2 {
        return;
    }
    if state == 0 {
        cx.quit();
        return;
    }
    let Some(window) = cx.windows().first().copied() else {
        cx.quit();
        return;
    };
    let language = view
        .update(cx, |this, _| this.prefs.language.clone())
        .unwrap_or_else(|_| "zh".into());
    let tr = |s: &str| aurora_gpui::locale::text(&language, s);
    let answer = window.update(cx, |_, window, cx| {
        window.prompt(
            PromptLevel::Warning,
            &tr("笔记尚未保存"),
            Some(&tr("退出将放弃当前草稿。")),
            &[tr("继续编辑").as_str(), tr("放弃并退出").as_str()],
            cx,
        )
    });
    if let Ok(answer) = answer {
        cx.spawn(async move |cx| {
            if answer.await == Ok(1) {
                let _ = view.update(cx, |this, _| {
                    this.dirty = false;
                    this.editing = false;
                });
                cx.update(|cx| cx.quit()).ok();
            }
        })
        .detach();
    }
}
fn open_desktop(services: AppHandle, prefs_path: PathBuf, cx: &mut App) {
    let prefs = Preferences::load(&prefs_path);
    configure_theme(&prefs, None, cx);
    diagnostics::event("Constructing native window");
    let window = cx
        .open_window(
            WindowOptions {
                show: false,
                // Match aurora-dict.desktop so Linux docks can group the window with its launcher.
                #[cfg(target_os = "linux")]
                app_id: Some("aurora-dict".into()),
                titlebar: Some(TitlebarOptions {
                    title: Some("Aurora Dict".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                #[cfg(target_os = "linux")]
                window_decorations: Some(WindowDecorations::Client),
                window_background: if cfg!(target_os = "linux") {
                    WindowBackgroundAppearance::Transparent
                } else {
                    WindowBackgroundAppearance::Opaque
                },
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(prefs.width), px(prefs.height)),
                    cx,
                ))),
                window_min_size: Some(size(
                    px(window_size::MIN_WIDTH),
                    px(window_size::MIN_HEIGHT),
                )),
                ..Default::default()
            },
            move |window, cx| {
                let view = cx.new(|cx| Desktop::new(services, prefs, prefs_path, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .expect("GPUI window");
    diagnostics::event("Initial scene ready");
    // open_window synchronously draws the first scene before returning. A hidden
    // macOS window has no display-link frames, so never wait for on_next_frame
    // to reveal it. Activate only after that initial draw has completed.
    window
        .update(cx, |_, window, _| {
            // GPUI's test windows have no HWND. Configure DWM only for the
            // real native executable, while retaining the startup activation test.
            #[cfg(all(target_os = "windows", not(test)))]
            window_chrome::configure_window_transitions(window);
            window.activate_window();
        })
        .expect("show GPUI window");
    diagnostics::event("Native window activated");
}

#[cfg(test)]
mod ui_tests;
