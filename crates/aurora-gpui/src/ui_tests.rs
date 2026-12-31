//! Headless tests run the real GPUI view and real SQLite service, with isolated data.
use super::*;
use core::prelude::v1::test;
use std::{cell::RefCell, rc::Rc};
fn setup<'a>(
    cx: &'a mut TestAppContext,
) -> (
    tempfile::TempDir,
    Entity<Desktop>,
    &'a mut VisualTestContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().to_owned();
    let services = AppHandle::new(data.clone(), data.join("missing-resources")).unwrap();
    cx.update(|cx| {
        gpui_component::init(cx);
        configure_theme(&Preferences::default(), None, cx);
    });
    let holder = Rc::new(RefCell::new(None));
    let target = holder.clone();
    let (_, visual) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| {
            Desktop::new(
                services,
                Preferences::default(),
                data.join("prefs.json"),
                window,
                cx,
            )
        });
        *target.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let view = holder.borrow_mut().take().unwrap();
    (dir, view, visual)
}
fn wait(view: &Entity<Desktop>, cx: &mut VisualTestContext, key: &str) {
    for _ in 0..500 {
        let pending = cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.poll(window, cx);
                this.pending.contains(key)
            })
        });
        if !pending {
            cx.run_until_parked();
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("Timed out waiting for {key}");
}
#[gpui::test]
fn native_markdown_save_and_delete(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.navigate(2, window, cx);
            this.edit(Value::Null, window, cx);
            this.word
                .update(cx, |s, cx| s.set_value("serendipity", window, cx));
            this.definition.update(cx, |s, cx| {
                s.set_value("## 释义\n\n**n.** 意外的幸运", window, cx)
            });
            this.examples.update(cx, |s, cx| {
                s.set_value("- A moment of serendipity.", window, cx)
            });
            this.save_entry(cx);
        })
    });
    wait(&view, cx, "save");
    wait(&view, cx, "book");
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            assert!(!this.editing);
            assert!(!this.dirty);
            assert_eq!(this.book.len(), 1);
            let id = this.selected.unwrap();
            assert_eq!(
                this.selected_entry()["definitionMarkdown"],
                "## 释义\n\n**n.** 意外的幸运"
            );
            this.send(
                "delete",
                "delete_vocabulary_entry",
                json!({"id":id}),
                Duration::ZERO,
                cx,
            );
        })
    });
    wait(&view, cx, "delete");
    wait(&view, cx, "book");
    cx.update(|_, cx| view.update(cx, |this, _| assert!(this.book.is_empty())));
}
#[gpui::test]
fn stale_lookup_reply_is_ignored(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.latest.insert("lookup".into(), 900);
            this.tx
                .send(("lookup".into(), 900, Ok(json!({"word":"new"}))))
                .unwrap();
            this.tx
                .send(("lookup".into(), 899, Ok(json!({"word":"old"}))))
                .unwrap();
            this.poll(window, cx);
            assert_eq!(this.nav.result["word"], "new");
        })
    });
}
#[gpui::test]
fn graph_return_keeps_original_lookup(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.nav = Navigation {
                query: "still".into(),
                source: 2,
                result: json!({"word":"still"}),
                ..Default::default()
            };
            this.graph = json!({"word":"still","senses":[]});
            this.graph_open = true;
            this.nav.query = "quiet".into();
            this.cache
                .insert(this.cache_key(), json!({"word":"quiet"}), 100);
            this.nav.query = "still".into();
            this.follow("quiet".into(), window, cx);
            assert_eq!(this.nav.query, "quiet");
            this.back(window, cx);
            assert_eq!(this.nav.query, "still");
            assert_eq!(this.nav.source, 2);
            assert_eq!(this.nav.result["word"], "still");
            assert_eq!(this.graph["word"], "still");
            assert!(this.graph_open);
        })
    });
}
#[gpui::test]
fn dirty_notes_block_page_switch(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            this.edit(Value::Null, window, cx);
            this.dirty = true;
            this.navigate(0, window, cx);
            assert_eq!(this.page, 2);
            assert_eq!(this.leave_page, Some(0));
            assert!(this.editing);
        })
    });
}
#[gpui::test]
fn all_native_pages_render_at_minimum_size(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.simulate_resize(size(px(600.), px(500.)));
    for page in 0..5 {
        cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.page = page;
                this.render(window, cx).into_any_element();
                cx.notify();
            })
        });
        cx.run_until_parked();
    }
}

#[gpui::test]
fn source_switch_preserves_unsubmitted_input(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.nav.query = "good".into();
            this.nav.source = 3;
            this.cache
                .insert(this.cache_key(), json!({"word":"good","senses":[]}), 100);
            this.input
                .update(cx, |s, cx| s.set_value("unsubmitted", window, cx));
            this.select_source(3, cx);
            assert_eq!(this.nav.query, "good");
            assert_eq!(this.nav.result["word"], "good");
            assert_eq!(this.input.read(cx).value().as_str(), "unsubmitted");
        })
    });
}
#[gpui::test]
fn deletion_of_another_word_preserves_draft(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.edit(
                json!({"id":1,"word":"first","syncVersion":"version"}),
                window,
                cx,
            );
            this.dirty = true;
            this.request_delete(2, cx);
            assert!(this.delete_confirm.is_none());
            assert!(this.editing);
            assert!(this.dirty);
            this.deleting_id = Some(2);
            this.latest.insert("delete".into(), 800);
            this.tx
                .send(("delete".into(), 800, Ok(Value::Null)))
                .unwrap();
            this.poll(window, cx);
            assert!(this.editing);
            assert!(this.dirty);
            assert_eq!(this.word.read(cx).value().as_str(), "first");
        })
    });
}
#[gpui::test]
fn model_change_rejects_old_response_and_cache(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.nav.query = "good".into();
            this.nav.source = 1;
            this.latest.insert("lookup-1".into(), 800);
            this.pending.insert("lookup-1".into());
            this.lookup_keys.insert(
                800,
                LookupRequest {
                    cache_key: this.cache_key(),
                    query: "good".into(),
                    source: 1,
                },
            );
            this.prefs.model = 2;
            this.persist(cx);
            this.tx
                .send((
                    "lookup-1".into(),
                    800,
                    Ok(json!({"word":"good","modelId":"qwen3-0.6b","content":"old"})),
                ))
                .unwrap();
            this.poll(window, cx);
            assert!(this.nav.result.is_null());
            assert!(this.cache.get(&this.cache_key()).is_none());
            assert!(!this.lookup_pending());
        })
    });
}
#[gpui::test]
fn late_graph_cannot_replace_new_word(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.latest.insert("graph".into(), 800);
            this.latest.insert("mnemonic".into(), 801);
            this.prefs.enabled_sources = vec![0];
            this.nav.source = 0;
            this.submit_query("new".into(), cx);
            this.tx
                .send(("graph".into(), 800, Ok(json!({"word":"old"}))))
                .unwrap();
            this.tx
                .send(("mnemonic".into(), 801, Ok(json!("old hint"))))
                .unwrap();
            this.poll(window, cx);
            assert!(this.graph.is_null());
            assert!(this.mnemonic.is_null());
        })
    });
}
#[gpui::test]
fn delete_key_confirms_only_on_word_list(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            this.book = vec![json!({"id":42,"word":"example"})];
            this.selected = Some(42);
            this.list_focus.focus(window);
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("delete");
    cx.update(|_, cx| view.update(cx, |this, _| assert_eq!(this.delete_confirm, Some(42))));
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.delete_confirm = None;
            this.book_search.update(cx, |s, cx| {
                s.set_value("text", window, cx);
                s.focus(window, cx);
            });
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("delete");
    cx.update(|_, cx| view.update(cx, |this, _| assert!(this.delete_confirm.is_none())));
}
#[gpui::test]
fn background_success_keeps_save_error_visible(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.latest.insert("save".into(), 800);
            this.latest.insert("llm".into(), 801);
            this.tx
                .send(("save".into(), 800, Err("stale note".into())))
                .unwrap();
            this.tx
                .send(("llm".into(), 801, Ok(json!({"models":[]}))))
                .unwrap();
            this.poll(window, cx);
            assert_eq!(
                this.request_errors.get("save").map(String::as_str),
                Some("stale note")
            );
        })
    });
}

#[gpui::test]
fn text_typed_after_save_keeps_its_draft(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window,cx|view.update(cx,|this,cx|{
        this.edit(json!({"id":1,"word":"good","definitionMarkdown":"old","syncVersion":"before"}),window,cx);
        this.saving_draft=Some(this.draft(cx));this.latest.insert("save".into(),800);this.pending.insert("save".into());
        this.definition.update(cx,|s,cx|s.set_value("new text typed during save",window,cx));
        this.tx.send(("save".into(),800,Ok(json!({"id":1,"word":"good","definitionMarkdown":"old","syncVersion":"after"})))).unwrap();this.poll(window,cx);
        assert!(this.editing);assert!(this.dirty);assert_eq!(this.definition.read(cx).value().as_str(),"new text typed during save");assert_eq!(this.edit_version.as_deref(),Some("after"));
    }));
}
#[gpui::test]
fn duplicate_new_note_keeps_user_content(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.edit(Value::Null, window, cx);
            this.word
                .update(cx, |s, cx| s.set_value("good", window, cx));
            this.definition
                .update(cx, |s, cx| s.set_value("my new note", window, cx));
            this.dirty = true;
            this.saving_draft = Some(this.draft(cx));
            this.latest.insert("save".into(), 800);
            this.tx
                .send((
                    "save".into(),
                    800,
                    Ok(json!({"id":1,"word":"good","definitionMarkdown":"existing note"})),
                ))
                .unwrap();
            this.poll(window, cx);
            assert!(this.editing);
            assert!(this.dirty);
            assert!(this.edit_id.is_none());
            assert_eq!(this.definition.read(cx).value().as_str(), "my new note");
            assert!(this.request_errors.contains_key("save"));
        })
    });
}
#[gpui::test]
fn plain_lookup_does_not_start_ai(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.nav.source = 0;
            this.submit_query("good".into(), cx);
            assert!(!this.pending.contains("lookup-1"));
            this.select_source(1, cx);
            assert!(this.pending.contains("lookup-1"));
        })
    });
}
#[gpui::test]
fn reset_selects_an_enabled_source(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.nav.source = 4;
            this.nav.query = "good".into();
            this.prefs.enabled_sources = vec![4];
            this.persist(cx);
            this.reset_settings(window, cx);
            assert!(this.prefs.enabled_sources.contains(&this.nav.source));
            assert_eq!(this.nav.source, 0);
        })
    });
}
#[gpui::test]
fn selection_lookup_waits_for_discard_choice(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            this.edit(Value::Null, window, cx);
            this.dirty = true;
            this.lookup_selection("selected".into(), window, cx);
            assert_eq!(this.page, 2);
            assert_eq!(this.pending_lookup.as_deref(), Some("selected"));
            this.discard_and_leave(window, cx);
            assert_eq!(this.page, 0);
            assert_eq!(this.nav.query, "selected");
            assert!(this.pending_lookup.is_none());
            assert!(!this.editing);
        })
    });
}
#[gpui::test]
fn opening_a_note_is_initially_clean(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.edit(
                json!({"id":1,"word":"good","definitionMarkdown":"saved content"}),
                window,
                cx,
            )
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| view.update(cx, |this, _| assert!(!this.dirty)));
}

#[gpui::test]
fn quit_waits_for_pending_save_and_preserves_dirty_note(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.edit(Value::Null, window, cx);
            this.word
                .update(cx, |s, cx| s.set_value("unsaved", window, cx));
            this.dirty = true;
            this.pending.insert("save".into());
        });
        request_quit(cx);
    });
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    cx.update(|_, cx| {
        view.update(cx, |this, _| {
            assert!(this.editing);
            this.pending.remove("save");
        });
        request_quit(cx);
    });
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("继续编辑");
    cx.run_until_parked();
    cx.update(|_, cx| view.update(cx, |this, _| assert!(this.editing && this.dirty)));
}
#[gpui::test]
fn interrupted_shutdown_recovers_the_exact_markdown_draft(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.edit(Value::Null, window, cx);
            this.word
                .update(cx, |s, cx| s.set_value("good", window, cx));
            this.definition.update(cx, |s, cx| {
                s.set_value("**adj.** 良好\n\n- note", window, cx)
            });
            this.dirty = true;
            this.backup_draft(cx);
            this.editing = false;
            this.dirty = false;
            this.word.update(cx, |s, cx| s.set_value("", window, cx));
            this.definition
                .update(cx, |s, cx| s.set_value("", window, cx));
            this.recover_draft(window, cx);
            assert!(this.editing && this.dirty);
            assert_eq!(this.page, 2);
            assert_eq!(this.word.read(cx).value().as_ref(), "good");
            assert_eq!(
                this.definition.read(cx).value().as_ref(),
                "**adj.** 良好\n\n- note"
            );
        })
    });
}

#[gpui::test]
fn vocabulary_overview_and_detail_stay_inside_the_smallest_window(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.simulate_resize(size(px(600.), px(500.)));
    for dark in [false, true] {
        for scale in [0.5, 1., 2.] {
            cx.update(|window,cx|view.update(cx,|this,cx|{
                this.prefs.dark=dark;this.prefs.scale=scale;configure_theme(&this.prefs,Some(window),cx);
                this.book=vec![json!({"id":1,"word":"serendipity","phonetic":"/ˌserənˈdɪpəti/","definitionMarkdown":"**n.** 意外发现美好事物的幸运\n\nAn unexpected discovery."})];
                this.selected=Some(1);this.page=2;cx.notify();
            }));
            cx.run_until_parked();
            let root = cx.debug_bounds("aurora-root").unwrap();
            let list = cx.debug_bounds("vocabulary-list").unwrap();
            assert!(list.left() >= root.left() && list.right() <= root.right());
            cx.update(|_, cx| assert!(!view.read(cx).book_detail_open));
            cx.update(|_, cx| {
                view.update(cx, |this, cx| {
                    this.book_detail_open = true;
                    cx.notify();
                })
            });
            cx.run_until_parked();
            let detail = cx.debug_bounds("vocabulary-detail").unwrap();
            assert!(
                detail.left() >= root.left() && detail.right() <= root.right(),
                "Detail overflows at {scale}: {detail:?}, {root:?}"
            );
            cx.update(|_, cx| assert!(view.read(cx).book_detail_open));
            cx.update(|_, cx| {
                view.update(cx, |this, cx| {
                    this.book_detail_open = false;
                    cx.notify();
                })
            });
        }
    }
}

#[gpui::test]
fn submitting_an_empty_query_clears_old_results(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.nav.query = "old".into();
            this.nav.result = json!({"word":"old"});
            this.graph = json!({"word":"old"});
            this.graph_open = true;
            this.suggestions = vec!["older".into()];
            this.pending.insert("graph".into());
            this.pending.insert("lookup-0".into());
            this.input.update(cx, |s, cx| s.set_value(" ", window, cx));
            this.lookup(cx);
            assert!(this.nav.query.is_empty());
            assert!(this.nav.result.is_null());
            assert!(this.graph.is_null());
            assert!(!this.graph_open);
            assert!(this.suggestions.is_empty());
            assert!(!this.pending.contains("graph"));
            assert!(!this.pending.contains("lookup-0"));
        })
    });
}

#[test]
fn markdown_pos_ranges_preserve_prose_and_utf8_offsets() {
    use gpui_component::text::dictionary_pos_ranges;
    let text = "n. 意外的幸运\nAn unexpected discovery.\nadj. / adv. 非常好";
    let labels: Vec<_> = dictionary_pos_ranges(text)
        .into_iter()
        .map(|r| &text[r])
        .collect();
    assert_eq!(labels, vec!["n.", "adj. / adv."]);
    assert!(dictionary_pos_ranges("A good day. Normal prose.").is_empty());
    assert_eq!(dictionary_pos_ranges("noun"), vec![0..4]);
}

#[gpui::test]
fn keyboard_suggestions_submit_the_highlighted_word(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.input.update(cx, |s, cx| {
                s.set_value("goo", window, cx);
                s.focus(window, cx);
            });
            this.suggestions = vec!["good".into(), "goodness".into()];
            this.suggestion_index = None;
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    cx.update(|_, cx| view.update(cx, |this, _| assert_eq!(this.suggestion_index, Some(0))));
    cx.simulate_keystrokes("enter");
    cx.update(|_, cx| view.update(cx, |this, _| assert_eq!(this.nav.query, "good")));
}
#[gpui::test]
fn filled_settings_and_quiz_states_render_in_both_languages(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    for (language, dark) in [("zh", false), ("en", true)] {
        for tab in 0..3 {
            cx.update(|window, cx| {
                view.update(cx, |this, cx| {
                    this.page = 3;
                    this.settings_tab = tab;
                    this.prefs.language = language.into();
                    this.prefs.dark = dark;
                    configure_theme(&this.prefs, Some(window), cx);
                    cx.notify();
                })
            });
            cx.run_until_parked();
            let root = cx.debug_bounds("aurora-root").unwrap();
            let content = cx.debug_bounds("page-scroll").unwrap();
            assert!(content.right() <= root.right());
            assert!(content.size.height > px(0.));
        }
        for choice in [None, Some(1)] {
            cx.update(|_,cx|view.update(cx,|this,cx|{
                this.page=4;this.quiz_queue=vec![json!({"word":"good"})];
                this.question=json!({"sentence":"This is a ____ day.","translation":"这是美好的一天。","options":["good","dark","cold","long"],"correctIndex":0,"explanation":"good 表示美好的。"});
                this.choice=choice;cx.notify();
            }));
            cx.run_until_parked();
            let first = cx.debug_bounds("quiz-option-0").unwrap();
            let second = cx.debug_bounds("quiz-option-1").unwrap();
            assert!(first.bottom() < second.top());
            cx.simulate_click(first.center(), Modifiers::none());
            cx.run_until_parked();
            cx.update(|_, cx| assert_eq!(view.read(cx).choice, choice.or(Some(0))));
        }
    }
}

#[gpui::test]
fn startup_reveals_the_window_without_waiting_for_a_hidden_frame(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let host = AppHandle::new(dir.path().into(), dir.path().join("resources")).unwrap();
    cx.update(|cx| {
        gpui_component::init(cx);
        open_desktop(host, dir.path().join("preferences.json"), cx);
        assert!(
            cx.active_window().is_some(),
            "Startup left the window hidden"
        );
    });
}

#[gpui::test]
fn suggestions_overlay_the_page_without_stretching_the_search_box(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.suggestions = vec!["good".into(), "goodness".into()];
            cx.notify();
        })
    });
    cx.run_until_parked();
    let search = cx.debug_bounds("query-search").unwrap();
    let popup = cx.debug_bounds("suggestion-popup").unwrap();
    assert!(
        search.size.height <= px(62.),
        "Suggestions stretched search: {search:?}"
    );
    assert!(popup.top() >= search.bottom() - px(1.));
    assert_eq!(
        popup.left(),
        search.left(),
        "Suggestion and search left edges must align"
    );
    assert_eq!(
        popup.right(),
        search.right(),
        "Suggestion and search right edges must align"
    );
}
#[gpui::test]
fn source_drop_inserts_before_target_while_keyboard_moves_by_offset(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.drop_source(0, 2, cx);
            assert_eq!(this.prefs.source_order, vec![1, 0, 2, 3, 4]);
            this.move_source(0, 2, cx);
            assert_eq!(this.prefs.source_order, vec![1, 2, 0, 3, 4]);
        })
    });
}
#[test]
fn local_sense_groups_keep_parts_of_speech_and_numbered_meanings() {
    let entry = json!({"pos":"n.","translation":"n. 善意；好处\na. 优良的;合适的"});
    assert_eq!(
        aurora_gpui::model::local_senses(&entry),
        vec![
            ("n.".into(), vec!["善意".into(), "好处".into()]),
            ("a.".into(), vec!["优良的".into(), "合适的".into()])
        ]
    );
}

#[gpui::test]
fn dictionary_settings_preserve_unrelated_translation(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.latest.insert("translation".into(), 800);
            this.pending.insert("translation".into());
            this.latest.insert("lookup-0".into(), 801);
            this.pending.insert("lookup-0".into());
            this.nav.source = 0;
            this.nav.result = json!({"word":"good"});
            this.prefs.dictionary_prompt = "A new dictionary prompt".into();
            this.persist(cx);
            assert!(this.pending.contains("translation"));
            assert!(this.pending.contains("lookup-0"));
            assert_eq!(this.nav.result["word"], "good");
            this.tx
                .send((
                    "translation".into(),
                    800,
                    Ok(json!({"content":"translation completed"})),
                ))
                .unwrap();
            this.poll(window, cx);
            assert_eq!(this.translation["content"], "translation completed");
        })
    });
}
#[gpui::test]
fn dismissing_or_disabling_suggestions_rejects_late_responses(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            for disable in [false, true] {
                this.latest.insert("suggest".into(), 800);
                this.pending.insert("suggest".into());
                this.suggestions = vec!["good".into()];
                this.suggestion_index = Some(0);
                if disable {
                    this.prefs.suggestions = false;
                    this.persist(cx);
                } else {
                    this.dismiss_suggestions();
                }
                this.tx
                    .send((
                        "suggest".into(),
                        800,
                        Ok(json!({"suggestions":["goodness"]})),
                    ))
                    .unwrap();
                this.poll(window, cx);
                assert!(this.suggestions.is_empty());
                assert!(this.suggestion_index.is_none());
            }
        })
    });
}

#[gpui::test]
fn returning_to_ai_uses_only_completed_current_model_results(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.nav.query = "good".into();
            this.nav.source = 1;
            this.cache.insert(
                this.cache_key(),
                json!({"word":"good","content":"old model"}),
                100,
            );
            this.nav
                .history
                .push(("good".into(), 1, json!({"content":"partial"})));
            this.nav.query = "kind".into();
            this.prefs.model = 2;
            this.persist(cx);
            this.back(window, cx);
            assert!(this.nav.result.is_null());
            assert!(this.lookup_pending());
            this.invalidate_lookups();
            this.cache.insert(
                this.cache_key(),
                json!({"word":"good","content":"completed new model"}),
                100,
            );
            this.nav
                .history
                .push(("good".into(), 1, json!({"content":"partial"})));
            this.nav.query = "kind".into();
            this.back(window, cx);
            assert_eq!(this.nav.result["content"], "completed new model");
            assert!(!this.lookup_pending());
        })
    });
}
#[gpui::test]
fn escape_from_the_search_input_dismisses_inflight_suggestions(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.input.update(cx, |input, cx| input.focus(window, cx));
            this.suggestions = vec!["good".into()];
            this.latest.insert("suggest".into(), 800);
            this.pending.insert("suggest".into());
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.tx
                .send((
                    "suggest".into(),
                    800,
                    Ok(json!({"suggestions":["goodness"]})),
                ))
                .unwrap();
            this.poll(window, cx);
            assert!(this.suggestions.is_empty());
            assert!(!this.pending.contains("suggest"));
        })
    });
}

#[gpui::test]
fn changing_pages_starts_at_the_top_without_discarding_a_dirty_editor(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            this.page_scroll.set_offset(point(px(0.), px(-180.)));
            this.navigate(1, window, cx);
            assert_eq!(this.page_scroll.offset(), point(px(0.), px(0.)));
            this.page = 2;
            this.editing = true;
            this.dirty = true;
            this.page_scroll.set_offset(point(px(0.), px(-180.)));
            this.navigate(1, window, cx);
            assert_eq!(this.page, 2);
            assert_eq!(this.page_scroll.offset(), point(px(0.), px(-180.)));
        })
    });
}

#[gpui::test]
fn successful_book_file_change_clears_the_previous_editor(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| view.update(cx, |this, cx| {
        this.edit(json!({"id":17,"word":"old","syncVersion":"old-version","definitionMarkdown":"old note"}), window, cx);
        this.book = vec![json!({"id":17,"word":"old"})];
        this.quiz_finished = true;
        this.file_changes_book = true;
        this.latest.insert("files".into(), 900);
        this.pending.insert("files".into());
        this.tx.send(("files".into(),900,Ok(json!({"path":"new-book.sqlite3"})))).unwrap();
        this.poll(window,cx);
        assert!(this.book.is_empty());
        assert_eq!(this.book_generation, 1);
        assert!(!this.quiz_finished);
        assert!(!this.editing);
        assert!(this.edit_id.is_none());
        assert!(this.edit_version.is_none());
        assert!(this.selected.is_none());
        assert!(this.word.read(cx).value().is_empty());
        assert!(this.definition.read(cx).value().is_empty());
    }));
}
#[gpui::test]
fn saving_collins_uses_its_own_examples(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|_,cx|view.update(cx,|this,cx|{
        this.section=1;
        this.add_lookup_result(json!({"word":"good","examples":[{"english":"Concise example"}],"sections":[
            {"id":"simple","senses":[{"partOfSpeech":"adj.","definitions":["concise"]}],"examples":[{"english":"Concise example"}]},
            {"id":"collins","senses":[{"partOfSpeech":"adj.","definitions":["Collins definition"]}],"examples":[{"english":"Collins example","translation":"柯林斯例句"}]}
        ]}),cx);
    }));
    wait(&view, cx, "add");
    wait(&view, cx, "book");
    cx.update(|_, cx| {
        view.update(cx, |this, _| {
            assert!(string(&this.book[0], "definitionMarkdown").contains("Collins definition"));
            let examples = string(&this.book[0], "examplesMarkdown");
            assert!(examples.contains("Collins example"));
            assert!(!examples.contains("Concise example"));
        })
    });
}

#[gpui::test]
fn export_preserves_the_clean_note_editor(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.edit(
                json!({"id":17,"word":"old","syncVersion":"version","definitionMarkdown":"note"}),
                window,
                cx,
            );
            this.file_changes_book = false;
            this.latest.insert("files".into(), 900);
            this.pending.insert("files".into());
            this.tx
                .send(("files".into(), 900, Ok(json!({"path":"copy.sqlite3"}))))
                .unwrap();
            this.poll(window, cx);
            assert!(this.editing);
            assert_eq!(this.edit_id, Some(17));
            assert_eq!(this.word.read(cx).value(), "old");
        })
    });
}

#[gpui::test]
fn picker_completion_rechecks_drafts_and_pending_mutations(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.edit(json!({"word":"unsaved"}), window, cx);
            this.dirty = true;
            this.begin_file_operation(
                "open_vocabulary_book",
                json!({"sourcePath":"never-opened.sqlite3"}),
                cx,
            );
            assert!(!this.pending.contains("files"));
            assert!(!this.file_changes_book);
            this.dirty = false;
            this.pending.insert("add".into());
            this.begin_file_operation(
                "open_vocabulary_book",
                json!({"sourcePath":"never-opened.sqlite3"}),
                cx,
            );
            assert!(!this.pending.contains("files"));
            this.pending.remove("add");
            this.file_changes_book = true;
            this.save_entry(cx);
            assert!(!this.pending.contains("save"));
        })
    });
}

#[gpui::test]
fn clicking_graph_word_and_header_back_restores_the_original_entry(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.simulate_resize(size(px(650.), px(1000.)));
    cx.update(|_, cx| view.update(cx, |this, cx| {
        this.prefs.enabled_sources = vec![0];
        this.nav.query = "still".into();
        this.nav.source = 0;
        this.nav.result = json!({"entries":[{"word":"still","translation":"安静"}]});
        this.graph = json!({"word":"still","senses":[{"partOfSpeech":"adj.","gloss":"calm","synonyms":[{"word":"quiet"}]}]});
        this.graph_open = true;
        this.service_fixtures.insert("lookup_local".into(), json!({"entries":[{"word":"quiet"}]}));
        this.service_fixtures.insert("lookup_word_graph".into(), json!({"word":"quiet"}));
        cx.notify();
    }));
    cx.run_until_parked();
    let node = cx.debug_bounds("graph-synonym-0-0").unwrap();
    cx.simulate_click(node.center(), Modifiers::none());
    wait(&view, cx, "lookup-0");
    wait(&view, cx, "graph");
    cx.update(|_, cx| assert_eq!(view.read(cx).nav.query, "quiet"));
    let back = cx.debug_bounds("graph-back").unwrap();
    cx.simulate_click(back.center(), Modifiers::none());
    cx.update(|_, cx| {
        let this = view.read(cx);
        assert_eq!(this.nav.query, "still");
        assert_eq!(this.nav.result["entries"][0]["translation"], "安静");
        assert_eq!(this.graph["word"], "still");
        assert!(this.nav.history.is_empty());
    });
}

fn click_context_item(cx: &mut VisualTestContext, position: Point<Pixels>, item: &'static str) {
    cx.simulate_mouse_down(position, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(position, MouseButton::Right, Modifiers::none());
    let bounds = cx.debug_bounds(item).unwrap();
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    cx.simulate_click(bounds.center(), Modifiers::none());
}

#[gpui::test]
fn definition_right_click_copies_the_full_drag_selection(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.simulate_resize(size(px(650.), px(700.)));
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.nav.query = "hotel".into();
            this.nav.source = 0;
            this.nav.result =
                json!({"entries":[{"word":"hotel","translation":"旅馆；瑞士酒店 hotel；宾馆"}]});
            cx.notify();
        });
    });
    cx.run_until_parked();
    let row = cx.debug_bounds("markdown-local-hotel-0-0-1").unwrap();
    let start = point(row.left() + px(1.), row.center().y);
    let end = start + point(px(140.), px(0.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    let position = start + point(px(15.), px(0.));
    click_context_item(cx, position, "popup-item-Integer(2)");
    cx.update(|_, cx| {
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("瑞士酒店 hotel"));
    });
}

#[gpui::test]
fn definition_right_click_targets_chinese_and_english_under_pointer(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.simulate_resize(size(px(650.), px(700.)));
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.prefs.dark = true;
            configure_theme(&this.prefs, Some(window), cx);
            this.prefs.enabled_sources = vec![0];
            this.nav.query = "hotel".into();
            this.nav.source = 0;
            this.nav.result = json!({"entries":[
                {"word":"hotel","translation":"瑞士酒店，旅馆；**quiet** room"}
            ]});
            this.service_fixtures.insert(
                "lookup_local".into(),
                json!({"entries":[{"word":"瑞士酒店","translation":"hotel"}]}),
            );
            cx.notify();
        });
    });
    cx.run_until_parked();
    let first = cx.debug_bounds("markdown-local-hotel-0-0-0").unwrap();
    let blank = point(first.right() - px(5.), first.center().y);
    cx.simulate_mouse_down(blank, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(blank, MouseButton::Right, Modifiers::none());
    assert!(cx.debug_bounds("popup-item-Integer(0)").is_none());
    let pos = point(first.left() + px(20.), first.center().y);
    click_context_item(cx, pos, "popup-item-Integer(1)");
    wait(&view, cx, "selected-lookup");
    wait(&view, cx, "add");
    wait(&view, cx, "book");
    cx.update(|_, cx| {
        view.update(cx, |this, _| {
            assert_eq!(this.book.len(), 1);
            assert_eq!(this.book[0]["word"], "瑞士酒店");
            this.service_fixtures.insert(
                "lookup_local".into(),
                json!({"entries":[{"word":"quiet","translation":"安静"}]}),
            );
        });
    });
    let second = cx.debug_bounds("markdown-local-hotel-0-0-1").unwrap();
    let pos = point(second.left() + px(10.), second.center().y);
    click_context_item(cx, pos, "popup-item-Integer(0)");
    wait(&view, cx, "lookup-0");
    cx.update(|_, cx| assert_eq!(view.read(cx).nav.query, "quiet"));
}

#[gpui::test]
fn vocabulary_right_click_does_not_leave_a_menu_on_sibling_cards(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            this.book = vec![
                json!({"id":1,"word":"first"}),
                json!({"id":2,"word":"second"}),
            ];
            cx.notify();
        });
    });
    cx.run_until_parked();
    let pos = cx.debug_bounds("book-entry-1").unwrap().center();
    cx.simulate_mouse_down(pos, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(pos, MouseButton::Right, Modifiers::none());
    assert!(cx.debug_bounds("popup-item-Integer(0)").is_some());
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.book.pop();
            cx.notify();
        });
    });
    cx.run_until_parked();
    let first = cx.debug_bounds("book-entry-0").unwrap();
    cx.simulate_click(first.center(), Modifiers::none());
    cx.update(|_, cx| assert!(view.read(cx).book_detail_open));
}

#[gpui::test]
fn disabled_paste_does_not_clear_the_translation_selection(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    let text = "translation example";
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.navigate(1, window, cx);
            this.translation_input.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                input.focus(window, cx);
            });
        });
    });
    cx.run_until_parked();
    cx.dispatch_action(gpui_component::input::SelectAll);
    let card = cx.debug_bounds("translation-card").unwrap();
    let pos = card.origin + point(px(44.), px(36.));
    cx.simulate_mouse_down(pos, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(pos, MouseButton::Right, Modifiers::none());
    assert!(cx.debug_bounds("popup-item-Integer(7)").is_some());
    let paste = cx.debug_bounds("popup-item-Integer(2)").unwrap();
    cx.simulate_click(paste.center(), Modifiers::none());
    let copy = cx.debug_bounds("popup-item-Integer(1)").unwrap();
    cx.simulate_click(copy.center(), Modifiers::none());
    cx.update(|_, cx| {
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some(text));
    });
}

#[gpui::test]
fn input_right_click_keeps_copy_and_adds_the_selected_word(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.prefs.suggestions = false;
            this.input.update(cx, |s, cx| {
                s.set_value("still", window, cx);
                s.focus(window, cx);
            });
            this.service_fixtures.insert(
                "lookup_local".into(),
                json!({"entries":[{"word":"still","translation":"静止"}]}),
            );
            window.dispatch_action(Box::new(gpui_component::input::SelectAll), cx);
        })
    });
    cx.run_until_parked();
    let search = cx.debug_bounds("query-search").unwrap();
    let position = point(search.left() + px(65.), search.center().y);
    cx.simulate_mouse_down(position, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(position, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("popup-item-Integer(1)").is_some(),
        "Copy remains in the input menu"
    );
    let add = cx
        .debug_bounds("popup-item-Integer(7)")
        .expect("Add selection action");
    cx.simulate_click(add.center(), Modifiers::none());
    wait(&view, cx, "selected-lookup");
    wait(&view, cx, "add");
    wait(&view, cx, "book");
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).book.len(), 1);
        assert_eq!(view.read(cx).book[0]["word"], "still");
    });
}

#[gpui::test]
fn vocabulary_starts_with_overview_and_opens_detail_only_after_card_click(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.book = vec![json!({"id":1,"word":"good","definitionMarkdown":"好的"})];
            this.selected = Some(1);
            this.navigate(2, window, cx);
            this.invalidate("book");
            cx.notify();
        })
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("vocabulary-list").is_some());
    assert!(
        cx.debug_bounds("vocabulary-detail").is_none(),
        "Opening the book must show only the overview"
    );
    let card = cx.debug_bounds("book-entry-0").unwrap();
    cx.simulate_click(card.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("vocabulary-detail").is_some());
    cx.update(|_, cx| assert!(view.read(cx).book_detail_open));
    let back = cx.debug_bounds("book-back").unwrap();
    cx.simulate_click(back.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("vocabulary-list").is_some());
    cx.update(|_, cx| assert!(!view.read(cx).book_detail_open));
}

#[gpui::test]
fn overview_return_protects_dirty_notes_and_overview_can_confirm_deletion(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            let entry = json!({"id":1,"word":"good","definitionMarkdown":"original"});
            this.book = vec![entry.clone()];
            this.edit(entry, window, cx);
            this.definition
                .update(cx, |s, cx| s.set_value("unsaved", window, cx));
            this.dirty = true;
            cx.notify();
        })
    });
    cx.run_until_parked();
    let back = cx.debug_bounds("book-back").unwrap();
    cx.simulate_click(back.center(), Modifiers::none());
    cx.run_until_parked();
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            assert!(this.editing && this.book_detail_open && this.dirty);
            assert_eq!(this.leave_page, Some(2));
            this.discard_and_leave(window, cx);
            this.invalidate("book");
            assert!(!this.book_detail_open && !this.editing);
            this.request_delete(1, cx);
        })
    });
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("book-confirm-delete").is_some(),
        "Deletion requested from the overview must have a visible confirmation action"
    );
}

#[gpui::test]
fn enlarged_primary_menus_fit_the_header(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    for width in [600., 650., 800.] {
        cx.simulate_resize(size(px(width), px(700.)));
        for language in ["zh", "en"] {
            for scale in [1., 1.2, 2.] {
                cx.update(|window, cx| {
                    view.update(cx, |this, cx| {
                        this.page = 0;
                        this.prefs.language = language.into();
                        this.prefs.scale = scale;
                        configure_theme(&this.prefs, Some(window), cx);
                        cx.notify();
                    })
                });
                cx.run_until_parked();
                let nav = cx.debug_bounds("primary-nav").unwrap();
                let heading = cx.debug_bounds("page-heading").unwrap();
                let root = cx.debug_bounds("aurora-root").unwrap();
                assert!(
                    nav.right() <= root.right(),
                    "Navigation overflow at {width}/{language}/{scale}: {nav:?}"
                );
                assert!(heading.right()<=nav.left(),"Heading and primary menus overlap at {width}/{language}/{scale}: {heading:?} {nav:?}");
            }
        }
    }
}

#[gpui::test]
fn model_actions_are_aligned_to_the_right(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.simulate_resize(size(px(650.), px(2400.)));
    cx.update(|_,cx|view.update(cx,|this,cx|{
        this.page=3;this.settings_tab=1;this.prefs.model=1;
        this.llm=json!({"models":[{"modelId":"qwen3-0.6b","installed":false,"partialBytes":0},{"modelId":"qwen3-1.7b","installed":true,"sizeBytes":1833953280u64},{"modelId":"qwen3-4b","installed":false,"partialBytes":1048576}]});cx.notify();
    }));
    cx.run_until_parked();
    for (row_name, actions_name) in [
        ("model-row-0", "model-actions-0"),
        ("model-row-1", "model-actions-1"),
        ("model-row-2", "model-actions-2"),
    ] {
        let row = cx.debug_bounds(row_name).unwrap();
        let actions = cx.debug_bounds(actions_name).unwrap();
        let root = cx.debug_bounds("aurora-root").unwrap();
        assert!(
            row.right() <= root.right(),
            "Model row outside the window: {row:?}, {root:?}"
        );
        assert!(
            (row.right() - actions.right()).abs() <= px(1.),
            "Actions must align with the row edge after pixel snapping"
        );
        assert!(
            (row.center().y - actions.center().y).abs() <= px(1.),
            "Actions must be vertically centered after border/pixel snapping"
        );
        assert!(
            row.size.height <= px(60.),
            "Model name, state and actions should share one row: {row:?}"
        );
    }
}

#[gpui::test]
fn double_click_from_overview_still_opens_the_editor_after_the_first_click_navigates(
    cx: &mut TestAppContext,
) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            this.book = vec![json!({"id":1,"word":"good","definitionMarkdown":"好的"})];
            this.selected = Some(1);
            cx.notify();
        })
    });
    cx.run_until_parked();
    let position = cx.debug_bounds("book-entry-0").unwrap().center();
    cx.simulate_click(position, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent {
        position,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(
            view.read(cx).editing,
            "Double-click must keep its edit shortcut across overview -> detail navigation"
        );
    });
}

#[gpui::test]
fn delete_key_after_opening_a_card_keeps_its_confirmation(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            this.book = vec![json!({"id":42,"word":"good","definitionMarkdown":"好的"})];
            cx.notify();
        })
    });
    cx.run_until_parked();
    let position = cx.debug_bounds("book-entry-0").unwrap().center();
    cx.simulate_click(position, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(view.read(cx).delete_confirm, Some(42)));
    assert!(cx.debug_bounds("book-confirm-delete").is_some());
}

#[gpui::test]
fn lower_overview_cards_keep_double_click_after_detail_changes_the_surface(
    cx: &mut TestAppContext,
) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.simulate_resize(size(px(650.), px(700.)));
    for index in [6, 10] {
        cx.update(|_, cx| view.update(cx, |this, cx| {
            this.page = 2;
            this.editing = false;
            this.book_detail_open = false;
            this.book = (0..12).map(|i| json!({"id":i+1,"word":format!("word-{i}"),"definitionMarkdown":"好的"})).collect();
            this.page_scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }));
        cx.run_until_parked();
        let selector = if index == 6 {
            "book-entry-6"
        } else {
            "book-entry-10"
        };
        let card = cx.debug_bounds(selector).unwrap();
        let page = cx.debug_bounds("page-scroll").unwrap();
        let delta = (page.bottom() - px(48.) - card.center().y).min(px(0.));
        if delta < px(0.) {
            cx.update(|_, cx| {
                view.update(cx, |this, cx| {
                    this.page_scroll.set_offset(point(px(0.), delta));
                    cx.notify();
                })
            });
            cx.run_until_parked();
        }
        let position = cx.debug_bounds(selector).unwrap().center();
        assert!(page.contains(&position));
        cx.simulate_click(position, Modifiers::none());
        cx.run_until_parked();
        assert!(
            position.y > cx.debug_bounds("vocabulary-detail").unwrap().bottom(),
            "Exercise the surface below the new detail card"
        );
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(
                view.read(cx).editing,
                "Lower/scrolled card {index} must still support double-click editing"
            );
            assert_eq!(view.read(cx).edit_id, Some(index as i64 + 1));
        });
    }
}

#[gpui::test]
fn merriam_without_a_key_shows_the_configuration_hint(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.nav.query = "good".into();
            this.nav.source = 4;
            this.prefs.api_key.clear();
            this.prefs.enabled_sources = vec![4];
            this.request_source(4, cx);
        })
    });
    wait(&view, cx, "lookup-4");
    cx.update(|_, cx| {
        let error = &view.read(cx).request_errors["lookup-4"];
        assert_eq!(error, "请先在设置中填写 Merriam-Webster API Key。");
        assert!(view.read(cx).nav.result.is_null());
    });
    cx.run_until_parked();
}

#[gpui::test]
fn primary_navigation_stays_fixed_across_pages_and_return_links(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    for width in [600., 650., 800.] {
        cx.simulate_resize(size(px(width), px(700.)));
        for language in ["zh", "en"] {
            for scale in [1., 1.2, 2.] {
                cx.update(|window, cx| {
                    view.update(cx, |this, cx| {
                        this.page = 0;
                        this.editing = false;
                        this.book_detail_open = false;
                        this.nav.history.clear();
                        this.prefs.language = language.into();
                        this.prefs.scale = scale;
                        configure_theme(&this.prefs, Some(window), cx);
                        cx.notify();
                    })
                });
                cx.run_until_parked();
                let baseline = cx.debug_bounds("primary-nav").unwrap();
                let selectors = [
                    "primary-nav-0",
                    "primary-nav-1",
                    "primary-nav-2",
                    "primary-nav-4",
                    "primary-nav-3",
                ];
                let buttons: Vec<_> = selectors
                    .iter()
                    .map(|selector| cx.debug_bounds(selector).unwrap())
                    .collect();
                for (page, detail, editing, returning) in [
                    (1, false, false, false),
                    (2, false, false, false),
                    (2, true, false, false),
                    (2, true, true, false),
                    (3, false, false, false),
                    (4, false, false, false),
                    (0, false, false, true),
                ] {
                    cx.update(|_, cx| {
                        view.update(cx, |this, cx| {
                            this.page = page;
                            this.book_detail_open = detail;
                            this.editing = editing;
                            this.nav.history = if returning {
                                vec![(
                                    "pneumonoultramicroscopicsilicovolcanoconiosis".into(),
                                    0,
                                    Value::Null,
                                )]
                            } else {
                                vec![]
                            };
                            cx.notify();
                        })
                    });
                    cx.run_until_parked();
                    let nav = cx.debug_bounds("primary-nav").unwrap();
                    assert_eq!(nav, baseline, "Navigation must stay fixed at {width}/{language}/{scale} page={page} detail={detail} editing={editing} returning={returning}");
                    for (selector, original) in selectors.iter().zip(&buttons) {
                        assert_eq!(
                            cx.debug_bounds(selector).unwrap(),
                            *original,
                            "Menu button {selector} changed with page state"
                        );
                    }
                    let heading = cx.debug_bounds("page-heading").unwrap();
                    assert!(
                        heading.right() <= nav.left(),
                        "Title/return link must not push into navigation: {heading:?} {nav:?}"
                    );
                    if returning {
                        let back = cx.debug_bounds("graph-back").unwrap();
                        assert!(
                            back.left() >= heading.left() && back.right() <= nav.left(),
                            "Long graph return labels must stay inside the heading area: {back:?}"
                        );
                    } else if page == 2 && detail {
                        let back = cx.debug_bounds("book-back").unwrap();
                        assert!(
                            back.left() >= heading.left() && back.right() <= nav.left(),
                            "Vocabulary return action must stay inside the heading area: {back:?}"
                        );
                    }
                }
            }
        }
    }
}

#[gpui::test]
fn compact_navigation_has_room_for_each_icon(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.simulate_resize(size(px(600.), px(500.)));
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.page = 2;
            this.book_detail_open = true;
            cx.notify();
        })
    });
    cx.run_until_parked();
    let mut previous = None;
    for selector in [
        "primary-nav-0",
        "primary-nav-1",
        "primary-nav-2",
        "primary-nav-4",
        "primary-nav-3",
    ] {
        let bounds = cx.debug_bounds(selector).unwrap();
        assert!(
            bounds.size.width >= px(32.),
            "Icon button {selector} is squeezed: {bounds:?}"
        );
        if let Some(right) = previous {
            assert!(bounds.left() >= right + px(3.));
        }
        previous = Some(bounds.right());
    }
}

#[gpui::test]
fn scrolled_suggestions_cannot_cover_or_intercept_the_header(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.simulate_resize(size(px(650.), px(700.)));
    cx.update(|window, cx| view.update(cx, |this, cx| {
        this.nav.query = "hefty".into();
        this.nav.result = json!({"entries": (0..12).map(|_| json!({"word":"hefty","translation":"庞大的；沉重的"})).collect::<Vec<_>>()});
        this.prefs.enabled_sources = vec![0];
        this.input.update(cx, |input, cx| input.focus(window, cx));
        this.suggestions = vec!["heftily".into(), "heftiness".into()];
        this.service_fixtures.insert("lookup_local".into(), json!({"entries":[{"word":"heftily"}]}));
        cx.notify();
    }));
    cx.run_until_parked();
    let viewport = cx.debug_bounds("page-scroll").unwrap();
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.page_scroll.set_offset(point(px(0.), px(-120.)));
            cx.notify();
        })
    });
    cx.run_until_parked();
    let popup = cx.debug_bounds("suggestion-popup").unwrap();
    let hidden_row = point(popup.left() + px(50.), popup.top() + px(18.));
    assert!(
        hidden_row.y < viewport.top() && hidden_row.y > px(48.),
        "Exercise the scrolled candidate over the fixed header: {popup:?} {viewport:?}"
    );
    cx.simulate_click(hidden_row, Modifiers::none());
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).nav.query,
            "hefty",
            "A candidate outside the scroll viewport must not receive header clicks"
        )
    });
}

struct OverlayMaskProbe {
    viewport: ScrollHandle,
    samples: Rc<RefCell<Vec<(&'static str, Bounds<Pixels>, Bounds<Pixels>)>>>,
}
impl Render for OverlayMaskProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let before = self.samples.clone();
        let after = self.samples.clone();
        div()
            .v_flex()
            .size_full()
            .px(px(20.))
            .child(div().h(px(100.)).flex_shrink_0())
            .child(
                div()
                    .id("probe-viewport")
                    .v_flex()
                    .w(px(300.))
                    .h(px(200.))
                    .flex_shrink_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.viewport)
                    .child(
                        div()
                            .relative()
                            .h(px(800.))
                            .flex_shrink_0()
                            .w_full()
                            .child(deferred(crate::scroll_overlay::scroll_overlay(
                                &self.viewport,
                                canvas(
                                    move |bounds, window, _| {
                                        before.borrow_mut().push((
                                            "prepaint",
                                            bounds,
                                            window.content_mask().bounds,
                                        ));
                                    },
                                    move |bounds, _, window, _| {
                                        after.borrow_mut().push((
                                            "paint",
                                            bounds,
                                            window.content_mask().bounds,
                                        ));
                                        window.paint_quad(outline(
                                            bounds.dilate(px(3.)),
                                            rgb(0x008080),
                                            BorderStyle::default(),
                                        ));
                                    },
                                )
                                .absolute()
                                .top(px(4.))
                                .left_0()
                                .w(px(60.))
                                .h(px(60.)),
                            ))),
                    ),
            )
    }
}

#[gpui::test]
fn deferred_overlays_keep_the_viewport_mask_during_hit_testing_and_paint(cx: &mut TestAppContext) {
    let viewport = ScrollHandle::new();
    let samples = Rc::new(RefCell::new(Vec::new()));
    let records = samples.clone();
    let handle = viewport.clone();
    let (view, cx) = cx.add_window_view(move |_, _| OverlayMaskProbe {
        viewport: handle,
        samples: records,
    });
    for offset in [0., -80., -350.] {
        samples.borrow_mut().clear();
        viewport.set_offset(point(px(0.), px(offset)));
        cx.update(|_, cx| view.update(cx, |_, cx| cx.notify()));
        cx.run_until_parked();
        let records = samples.borrow();
        assert!(records.iter().any(|(phase, _, _)| *phase == "prepaint"));
        assert!(records.iter().any(|(phase, _, _)| *phase == "paint"));
        for (phase, bounds, mask) in records.iter() {
            assert_eq!(
                mask.top(),
                px(100.),
                "Deferred {phase} escaped above the content area at scroll {offset}"
            );
            assert_eq!(
                mask.bottom(),
                px(300.),
                "Deferred {phase} escaped below the content area at scroll {offset}"
            );
            assert!(
                mask.left() <= bounds.left() - px(3.),
                "Keep horizontal room for the focus halo"
            );
            if offset == 0. {
                assert!(
                    bounds.top() - px(3.) >= mask.top(),
                    "Focus halo should remain visible at the top of an unscrolled page"
                );
            }
            if offset == -350. {
                assert!(bounds.intersect(mask).is_empty());
            }
        }
    }
}

#[gpui::test]
fn suggestions_fit_small_windows_and_the_last_candidate_remains_reachable(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    cx.simulate_resize(size(px(600.), px(500.)));
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.prefs.enabled_sources = vec![0];
            this.input.update(cx, |input, cx| input.focus(window, cx));
            this.suggestions = (0..10).map(|i| format!("candidate-{i}")).collect();
            this.service_fixtures.insert(
                "lookup_local".into(),
                json!({"entries":[{"word":"candidate-9"}]}),
            );
            cx.notify();
        })
    });
    cx.run_until_parked();
    let viewport = cx.debug_bounds("page-scroll").unwrap();
    let popup = cx.debug_bounds("suggestion-popup").unwrap();
    assert!(
        popup.bottom() <= viewport.bottom(),
        "Suggestions must fit above the fixed footer: {popup:?} {viewport:?}"
    );
    cx.simulate_event(ScrollWheelEvent {
        position: popup.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-500.))),
        ..Default::default()
    });
    cx.run_until_parked();
    let last = cx.debug_bounds("suggestion-row-9").unwrap().center();
    assert!(popup.contains(&last), "The final candidate must be reachable by scrolling the dropdown: popup={popup:?}, last={last:?}");
    cx.simulate_click(last, Modifiers::none());
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(view.read(cx).nav.query, "candidate-9"));
}

#[gpui::test]
fn resize_notifications_never_force_a_second_resize(cx: &mut TestAppContext) {
    let (_dir, _view, cx) = setup(cx);
    // The test platform has no native constraints. Notifications must only
    // observe the supplied size, even if it exceeds the real OS tracking limit.
    for (width, height) in [(790., 700.), (801., 710.), (850., 720.), (640., 650.)] {
        let requested = size(px(width), px(height));
        cx.simulate_resize(requested);
        cx.run_until_parked();
        cx.update(|window, _| {
            assert_eq!(
                window.bounds().size,
                requested,
                "A resize notification must never resize the native window again"
            );
            assert_eq!(
                window.viewport_size(),
                requested,
                "Native size and rendered viewport must stay in agreement"
            );
        });
    }
}

#[gpui::test]
fn continuous_resizing_saves_only_the_latest_size_after_idle(cx: &mut TestAppContext) {
    let (dir, view, cx) = setup(cx);
    let file = dir.path().join("prefs.json");
    cx.update(|_, cx| view.read(cx).prefs.save(&file).unwrap());
    let original = std::fs::read(&file).unwrap();
    cx.simulate_resize(size(px(660.), px(720.)));
    cx.run_until_parked();
    assert_eq!(
        std::fs::read(&file).unwrap(),
        original,
        "Do not write preferences during every drag event"
    );
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    cx.simulate_resize(size(px(730.), px(810.)));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(
        std::fs::read(&file).unwrap(),
        original,
        "A newer drag event must restart the idle delay"
    );
    cx.executor().advance_clock(Duration::from_millis(250));
    cx.run_until_parked();
    let saved = aurora_gpui::preferences::Preferences::load(&file);
    assert_eq!((saved.width, saved.height), (730., 810.));
}

#[gpui::test]
fn closing_before_resize_idle_flushes_the_latest_dimensions(cx: &mut TestAppContext) {
    let (dir, view, cx) = setup(cx);
    wait(&view, cx, "book");
    let file = dir.path().join("prefs.json");
    cx.update(|_, cx| view.read(cx).prefs.save(&file).unwrap());
    cx.simulate_resize(size(px(730.), px(810.)));
    cx.run_until_parked();
    assert_eq!(Preferences::load(&file).width, 650.);
    assert!(!cx.simulate_close(), "Close to tray keeps the window alive");
    cx.run_until_parked();
    let saved = Preferences::load(&file);
    assert_eq!((saved.width, saved.height), (730., 810.));
}

#[gpui::test]
fn title_bar_layout_and_linux_gtk_controls_fit_all_scales_and_themes(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    let platform = window_chrome::ChromePlatform::current();
    for width in [600., 650., 800.] {
        cx.simulate_resize(size(px(width), px(700.)));
        for dark in [false, true] {
            for scale in [0.5, 1.0, 1.5, 2.0] {
                for language in ["zh", "en"] {
                    cx.update(|window, cx| {
                        view.update(cx, |this, cx| {
                            this.prefs.dark = dark;
                            this.prefs.scale = scale;
                            this.prefs.language = language.into();
                            configure_theme(&this.prefs, Some(window), cx);
                            cx.notify();
                        })
                    });
                    cx.run_until_parked();
                    let bar = cx.debug_bounds("title-bar").unwrap();
                    let drag = cx.debug_bounds("title-bar-drag").unwrap();
                    assert_eq!(
                        bar.size.height,
                        px(36.),
                        "Titlebar height changed at {width}/{dark}/{scale}/{language}"
                    );
                    assert!(drag.left() >= bar.left() && drag.right() <= bar.right());

                    match platform {
                        window_chrome::ChromePlatform::Mac => {
                            assert!(cx.debug_bounds("window-controls").is_none());
                        }
                        window_chrome::ChromePlatform::Linux => {
                            let controls = cx.debug_bounds("window-controls").unwrap();
                            let min = cx.debug_bounds("caption-minimize").unwrap();
                            let zoom = cx.debug_bounds("caption-zoom").unwrap();
                            let close = cx.debug_bounds("caption-close").unwrap();
                            assert!(controls.left() >= drag.right() - px(0.5));
                            assert_eq!(controls.right(), bar.right());
                            assert!(min.left() > bar.center().x);
                            assert!(min.right() < zoom.left() && zoom.right() < close.left());
                            for btn in [min, zoom, close] {
                                assert_eq!(btn.size.width, px(window_chrome::GTK_CONTROL_SIZE));
                                assert_eq!(btn.size.height, px(window_chrome::GTK_CONTROL_SIZE));
                                assert_eq!(btn.top() - bar.top(), px(4.));
                                assert_eq!(bar.bottom() - btn.bottom(), px(4.));
                            }
                            assert_eq!(zoom.left() - min.right(), px(window_chrome::GTK_CONTROL_GAP));
                            assert_eq!(close.left() - zoom.right(), px(window_chrome::GTK_CONTROL_GAP));
                            assert_eq!(
                                bar.right() - close.right(),
                                px(window_chrome::GTK_CONTROL_RIGHT_PADDING)
                            );
                        }
                        window_chrome::ChromePlatform::Windows => {
                            let controls = cx.debug_bounds("window-controls").unwrap();
                            let min = cx.debug_bounds("caption-minimize").unwrap();
                            let zoom = cx.debug_bounds("caption-zoom").unwrap();
                            let close = cx.debug_bounds("caption-close").unwrap();
                            assert!(controls.left() >= drag.right() - px(0.5));
                            assert_eq!(controls.right(), bar.right());
                            assert_eq!(min.right(), zoom.left());
                            assert_eq!(zoom.right(), close.left());
                            for btn in [min, zoom, close] {
                                assert_eq!(btn.size.width, btn.size.height);
                                assert_eq!(btn.top(), bar.top());
                                assert_eq!(btn.bottom(), bar.bottom());
                            }
                            assert_eq!(close.right(), bar.right());
                        }
                    }
                }
            }
        }
    }
}

fn assert_joined(cx: &mut VisualTestContext, ids: &[&'static str], axis: Axis) {
    for pair in ids.windows(2) {
        let a = cx.debug_bounds(pair[0]).unwrap();
        let b = cx.debug_bounds(pair[1]).unwrap();
        assert!(a.size.width > px(0.) && a.size.height > px(0.));
        match axis {
            Axis::Horizontal => {
                assert_eq!(a.top_right(), b.origin, "{pair:?}");
                assert_eq!(a.bottom(), b.bottom(), "{pair:?}");
            }
            Axis::Vertical => {
                assert_eq!(a.bottom_left(), b.origin, "{pair:?}");
                assert_eq!(a.right(), b.right(), "{pair:?}");
            }
        }
    }
}

#[gpui::test]
fn settings_groups_keep_selection_limits_and_save_choices(cx: &mut TestAppContext) {
    let (dir, view, cx) = setup(cx);
    cx.simulate_resize(size(px(600.), px(3000.)));
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.prefs.language = "en".into();
            this.navigate(3, window, cx);
        })
    });
    cx.run_until_parked();
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let button = cx.debug_bounds(id).unwrap();
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
    };
    let saved = || Preferences::load(&dir.path().join("prefs.json"));
    let violet = cx.debug_bounds("theme-7").unwrap();
    let black = cx.debug_bounds("theme-8").unwrap();
    assert!(violet.right() < black.left());
    click(cx, "theme-8");
    assert!(saved().dark);
    assert_joined(cx, &["close-to-tray", "close-to-quit"], Axis::Horizontal);
    click(cx, "settings-tab-1");
    assert_joined(
        cx,
        &[
            "enabled-0",
            "enabled-1",
            "enabled-2",
            "enabled-3",
            "enabled-4",
        ],
        Axis::Vertical,
    );
    click(cx, "enabled-4");
    assert_eq!(saved().enabled_sources, vec![0, 1, 2, 3]);
    for id in ["enabled-0", "enabled-1", "enabled-2", "enabled-3"] {
        click(cx, id);
    }
    assert_eq!(saved().enabled_sources, vec![3]);
    click(cx, "enabled-4");
    assert_eq!(saved().enabled_sources, vec![3, 4]);
    assert_joined(cx, &["mirror", "official"], Axis::Horizontal);
    click(cx, "official");
    assert_eq!(saved().download_source, "official");
    assert_joined(cx, &["model-0", "model-1", "model-2"], Axis::Vertical);
    assert_joined(
        cx,
        &[
            "cache-limit-50",
            "cache-limit-100",
            "cache-limit-200",
            "cache-limit-500",
        ],
        Axis::Horizontal,
    );
    click(cx, "cache-limit-500");
    assert_eq!(saved().cache_limit, 500);
}

#[gpui::test]
fn close_options_default_to_tray_and_persist(cx: &mut TestAppContext) {
    let (dir, view, cx) = setup(cx);
    let path = dir.path().join("prefs.json");
    std::fs::write(&path, r#"{"language":"en"}"#).unwrap();
    assert!(Preferences::load(&path).close_to_tray);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            assert!(this.prefs.close_to_tray);
            this.navigate(3, window, cx);
        })
    });
    cx.run_until_parked();
    for (id, enabled) in [("close-to-quit", false), ("close-to-tray", true)] {
        assert_joined(cx, &["close-to-tray", "close-to-quit"], Axis::Horizontal);
        let button = cx.debug_bounds(id).unwrap();
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(Preferences::load(&path).close_to_tray, enabled);
    }
}

fn prepare_dirty_note(view: &Entity<Desktop>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.edit(Value::Null, window, cx);
            this.word
                .update(cx, |s, cx| s.set_value("unsaved", window, cx));
            this.dirty = true;
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).dirty));
}

#[gpui::test]
fn close_to_tray_keeps_the_draft_until_an_explicit_quit(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    prepare_dirty_note(&view, cx);
    assert!(!cx.simulate_close());
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    cx.update(|_, cx| {
        let this = view.read(cx);
        assert!(this.editing && this.dirty);
        assert_eq!(this.word.read(cx).value().to_string(), "unsaved");
        request_quit(cx);
    });
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
}

#[gpui::test]
fn native_close_prompts_before_discarding_dirty_note(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|_, cx| view.update(cx, |this, _| this.prefs.close_to_tray = false));
    prepare_dirty_note(&view, cx);
    // Windows caption buttons and macOS traffic lights use the OS close callback.
    assert!(!cx.simulate_close());
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("继续编辑");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).dirty));
}

#[cfg(target_os = "linux")]
#[gpui::test]
fn title_bar_close_button_prompts_before_discarding_dirty_note(cx: &mut TestAppContext) {
    let (_dir, view, cx) = setup(cx);
    cx.update(|_, cx| view.update(cx, |this, _| this.prefs.close_to_tray = false));
    prepare_dirty_note(&view, cx);
    let close = cx.debug_bounds("caption-close").unwrap();
    cx.simulate_click(close.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.has_pending_prompt(),
        "Clicking the title bar close button must prompt when a note is dirty"
    );
}

#[gpui::test]
fn download_error_dialog_and_settings_summary(cx: &mut TestAppContext) {
    use gpui_component::WindowExt;
    let (_dir, view, cx) = setup(cx);
    cx.simulate_resize(size(px(600.), px(500.)));
    let url = "https://example.org/models/qwen_3/model_name.gguf?x=1&y=2";
    let detail = format!(
        "网络中断。\n\n下载未完成，请手动下载：\n{url}\n\n保存到：\n/home/test/a_b/model_name.gguf"
    );
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.invalidate("download");
            this.download_model = MODELS[0].into();
            this.tx
                .send(("download".into(), this.serial, Err(detail.clone())))
                .unwrap();
            this.poll(window, cx);
            assert!(!this.request_errors.contains_key("download"));
            assert_eq!(this.download_error.as_ref().unwrap().summary, "网络中断。");
            assert!(window.has_active_dialog(cx));
        });
    });
    cx.run_until_parked();
    // GPUI uses wall time for the 250 ms dialog entrance animation.
    std::thread::sleep(Duration::from_millis(270));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let body = cx.debug_bounds("download-body").unwrap();
    let start = body.origin + point(px(1.), px(10.));
    let end = start + point(px(150.), px(0.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    });
    cx.update(|_, cx| {
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("网络中断。"));
    });
    for (button, expected) in [("copy-url", url), ("copy-details", detail.as_str())] {
        let bounds = cx.debug_bounds(button).unwrap();
        assert!(cx
            .debug_bounds("aurora-root")
            .unwrap()
            .contains(&bounds.center()));
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some(expected)
            )
        });
    }
    let close = cx.debug_bounds("close-download").unwrap();
    cx.simulate_click(close.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("download-details").is_none());
    cx.simulate_resize(size(px(650.), px(2400.)));
    cx.update(|window, cx| {
        assert!(!window.has_active_dialog(cx));
        view.update(cx, |this, cx| {
            this.page = 3;
            this.settings_tab = 1;
            cx.notify();
        });
    });
    cx.run_until_parked();
    let reopen = cx.debug_bounds("download-details").unwrap();
    let row_before = cx.debug_bounds("model-row-0").unwrap();
    cx.simulate_click(reopen.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("copy-details").is_some());
    cx.update(|window, cx| assert!(window.has_active_dialog(cx)));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|window, cx| {
        assert!(!window.has_active_dialog(cx));
        view.update(cx, |this, cx| {
            this.service_fixtures
                .insert("download_llm_model".into(), Value::Null);
            this.send(
                "download",
                "download_llm_model",
                json!({"modelId":MODELS[0]}),
                Duration::ZERO,
                cx,
            );
            assert!(this.download_error.is_none());
        });
    });
    wait(&view, cx, "download");
    cx.update(|_, cx| assert!(view.read(cx).download_error.is_none()));
    assert!(cx.debug_bounds("model-row-0").unwrap().top() < row_before.top());
}
