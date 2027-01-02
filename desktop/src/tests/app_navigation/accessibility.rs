use super::*;
use serde_json::Value;

fn snapshot(visual: &mut gpui::VisualTestContext) -> Value {
    visual.run_until_parked();
    let json = visual.update(|window, _| window.debug_a11y_tree_json().unwrap());
    let tree = serde_json::from_str(&json).unwrap();
    for node in nodes(&tree).filter(|node| node["role"] == "PasswordInput") {
        assert!(
            node.get("value").is_none(),
            "password input exported a value"
        );
    }
    tree
}

fn nodes(tree: &Value) -> impl Iterator<Item = &Value> {
    tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|node| &node["aria"])
}

fn named<'a>(tree: &'a Value, role: &str, label: &str) -> &'a Value {
    nodes(tree)
        .find(|node| node["role"] == role && node["label"] == label)
        .unwrap_or_else(|| panic!("missing {role}: {label}"))
}

pub(super) fn button_clickable(visual: &mut gpui::VisualTestContext, label: &str) -> bool {
    let tree = snapshot(visual);
    named(&tree, "Button", &i18n::text(label))["on_action"]
        .as_array()
        .is_some_and(|actions| actions.iter().any(|action| action == "Click"))
}

#[gpui::test]
fn tree_tracks_folders_selection_and_confirmation(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_accessibility_activation();
    let tree = snapshot(&mut visual);
    assert_eq!(named(&tree, "TreeItem", "work")["expanded"], false);
    assert_eq!(
        named(&tree, "TreeItem", "work")["description"],
        i18n::text("folder-collapsed")
    );
    assert_eq!(named(&tree, "TreeItem", "top-level")["selected"], true);
    assert!(!nodes(&tree).any(|n| n["label"] == "work/login"));
    window
        .update(cx, |app, _, cx| app.toggle_folder("work", cx))
        .unwrap();
    let tree = snapshot(&mut visual);
    assert_eq!(named(&tree, "TreeItem", "work")["expanded"], true);
    assert_eq!(
        named(&tree, "TreeItem", "work")["description"],
        i18n::text("folder-expanded")
    );
    assert_eq!(named(&tree, "TreeItem", "work/login")["level"], 2);
    window
        .update(cx, |app, window, cx| app.request_delete(window, cx))
        .unwrap();
    let tree = snapshot(&mut visual);
    let dialog = nodes(&tree).find(|n| n["role"] == "AlertDialog").unwrap();
    assert!(dialog["label"].as_str().unwrap().contains("top-level"));
    assert_eq!(
        dialog["description"],
        i18n::text("delete-entry-history-warning")
    );
    assert!(!nodes(&tree).any(|n| n["role"] == "Tree"));
}

#[gpui::test]
fn reveal_and_lock_announce_state_without_exposing_contents(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, true);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_accessibility_activation();
    let tree = snapshot(&mut visual);
    named(&tree, "Status", &i18n::text("entry-visible"));
    let hide = named(&tree, "Button", &i18n::text("hide-password"));
    assert!(
        hide["on_action"]
            .as_array()
            .unwrap()
            .iter()
            .any(|action| action == "Click")
    );
    assert!(!tree.to_string().contains("demo secret"));
    window
        .update(cx, |app, _, cx| {
            app.begin_edit(cx);
            app.replace_composer_content(Some(0..4), "private draft", cx);
        })
        .unwrap();
    let tree = snapshot(&mut visual);
    named(&tree, "Status", &i18n::text("entry-unsaved-warning"));
    assert!(!tree.to_string().contains("private draft"));
    window
        .update(cx, |app, _, cx| {
            app.replace_composer_content(Some(0.."private draft".len()), "demo", cx);
        })
        .unwrap();
    named(
        &snapshot(&mut visual),
        "Status",
        &i18n::text("entry-visible"),
    );
    window.update(cx, |app, _, cx| app.lock(cx)).unwrap();
    let tree = snapshot(&mut visual);
    named(&tree, "Dialog", &i18n::text("store-locked"));
    assert!(!nodes(&tree).any(|n| n["role"] == "TreeItem" || n["role"] == "SearchInput"));
}

#[gpui::test]
fn read_only_previews_never_export_decrypted_text(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_accessibility_activation();
    cx.update(|cx| cx.set_global(TextProbe::default()));
    for content in [
        format!(
            "start-a3j{}end-c8k",
            "middle-r5x ".repeat(editor_input::MAX_EDIT_BYTES / 10)
        ),
        format!(
            "start-a3j{}end-c8k",
            "middle-r5x\n".repeat(editor_input::MAX_EDIT_LINES)
        ),
    ] {
        let expected = &content[..content.len().min(editor_input::MAX_EDIT_BYTES)];
        window
            .update(cx, |app, _, cx| {
                let request = app.state.session.begin_reveal().unwrap();
                let secret =
                    Secret::from_bytes(Zeroizing::new(content.as_bytes().to_vec())).unwrap();
                assert!(
                    app.state
                        .session
                        .finish_reveal(&request, secret, true, Instant::now())
                );
                cx.notify();
            })
            .unwrap();
        let tree = snapshot(&mut visual);
        named(&tree, "Status", &i18n::text("entry-visible"));
        assert!(!nodes(&tree).any(|n| n["role"] == "PasswordInput"));
        let preview = rendered_text(&mut visual);
        assert!(preview.bounds().size.height > px(0.));
        assert!(
            preview.text() == expected,
            "missing or incorrect read-only preview"
        );
        let json = tree.to_string();
        for marker in ["start-a3j", "middle-r5x", "end-c8k"] {
            assert!(!json.contains(marker), "preview contents exposed");
        }
        window.update(cx, |app, _, cx| app.hide(cx)).unwrap();
    }
}

#[gpui::test]
fn composer_exposes_options_but_not_the_password_or_qr_payload(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Composer, false);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_accessibility_activation();
    const SECRET: &str = "fictional-private-phrase";
    window
        .update(cx, |app, _, cx| {
            app.select_composer_mode(ComposerMode::Memorable, cx);
        })
        .unwrap();
    assert!(!button_clickable(&mut visual, "show-qr-code"));
    let save = visual.debug_bounds("save-entry").unwrap();
    window
        .update(cx, |app, _, cx| {
            app.replace_composer_content(None, SECRET, cx);
        })
        .unwrap();
    let tree = snapshot(&mut visual);
    assert!(button_clickable(&mut visual, "show-qr-code"));
    assert_eq!(visual.debug_bounds("save-entry"), Some(save));
    let mode = named(&tree, "RadioButton", &i18n::text("memorable-phrase"));
    assert_eq!(mode["toggled"], "True");
    let slider = named(&tree, "Slider", &i18n::text("memorable-strength"));
    assert_eq!(slider["min_numeric_value"], MIN_MEMORABLE_WORDS as f64);
    assert_eq!(slider["max_numeric_value"], MAX_MEMORABLE_WORDS as f64);
    named(&tree, "PasswordInput", &i18n::text("custom-entry-contents"));
    assert!(!tree.to_string().contains(SECRET));
    window
        .update(cx, |app, window, cx| app.show_composer_qr(window, cx))
        .unwrap();
    let tree = snapshot(&mut visual);
    named(&tree, "Image", &i18n::text("qr-code-image"));
    assert!(!tree.to_string().contains(SECRET));
}
