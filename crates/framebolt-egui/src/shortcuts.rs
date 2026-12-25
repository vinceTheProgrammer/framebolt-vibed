//! Keyboard shortcuts (desktop, or tablets with keyboards).

use egui::{Key, KeyboardShortcut, Modifiers};
use framebolt_document::Tool;

use crate::{app::SharedApp, dialogs::{self, Dialog}};

pub const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
pub const REDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
pub const REDO_ALT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
pub const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
pub const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
pub const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
pub const SAVE_AS: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
pub const EXPORT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::E);
pub const SELECT_ALL: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::A);

pub fn handle(ctx: &egui::Context, shared: &mut SharedApp) {
    // Text fields and open dialogs get the keyboard to themselves.
    if ctx.wants_keyboard_input() || shared.dialog.is_some() {
        return;
    }

    let editor = &mut shared.editor;
    let mut dialog = None;
    let mut save = false;

    ctx.input_mut(|i| {
        if i.consume_shortcut(&REDO_ALT) || i.consume_shortcut(&REDO) {
            editor.redo();
        }
        if i.consume_shortcut(&UNDO) {
            editor.undo();
        }
        if i.consume_shortcut(&SAVE_AS) {
            dialog = Some(DialogKind::SaveAs);
        }
        if i.consume_shortcut(&SAVE) {
            save = true;
        }
        if i.consume_shortcut(&NEW) {
            dialog = Some(DialogKind::New);
        }
        if i.consume_shortcut(&OPEN) {
            dialog = Some(DialogKind::Open);
        }
        if i.consume_shortcut(&EXPORT) {
            dialog = Some(DialogKind::Export);
        }
        if i.consume_shortcut(&SELECT_ALL) {
            editor.select_all();
        }

        // Plain keys from here on: ignore them while Ctrl/Cmd is held.
        if i.modifiers.command || i.modifiers.alt {
            return;
        }
        for tool in Tool::ALL {
            let key = Key::from_name(&tool.shortcut().to_string());
            if key.is_some_and(|k| i.key_pressed(k)) {
                editor.tool = tool;
            }
        }
        if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
            editor.delete_selection();
        }
        if i.key_pressed(Key::Escape) {
            editor.selection.clear();
        }
        if i.key_pressed(Key::Enter) {
            editor.toggle_playback();
        }
        if i.key_pressed(Key::Comma) || i.key_pressed(Key::ArrowLeft) {
            editor.playing = false;
            editor.step_frame(false);
        }
        if i.key_pressed(Key::Period) || i.key_pressed(Key::ArrowRight) {
            editor.playing = false;
            editor.step_frame(true);
        }
        if i.key_pressed(Key::ArrowUp) {
            let layer = (editor.layer + 1).min(editor.doc.layers.len() - 1);
            editor.set_layer(layer);
        }
        if i.key_pressed(Key::ArrowDown) {
            editor.set_layer(editor.layer.saturating_sub(1));
        }
        if i.key_pressed(Key::F6) {
            if i.modifiers.shift {
                editor.duplicate_key();
            } else {
                editor.insert_blank_key();
            }
        }
        if i.key_pressed(Key::F5) {
            editor.insert_frame();
        }
        if i.key_pressed(Key::OpenBracket) {
            editor.brush_width = (editor.brush_width / 1.25).max(0.5);
            editor.eraser_radius = (editor.eraser_radius / 1.25).max(1.0);
        }
        if i.key_pressed(Key::CloseBracket) {
            editor.brush_width = (editor.brush_width * 1.25).min(400.0);
            editor.eraser_radius = (editor.eraser_radius * 1.25).min(400.0);
        }
        if i.key_pressed(Key::Num0) || i.key_pressed(Key::Home) {
            shared.fit_request = true;
        }
    });

    if save {
        dialogs::save(shared);
    }
    if let Some(kind) = dialog {
        shared.dialog = Some(match kind {
            DialogKind::New => Dialog::new_project(&shared.editor.doc),
            DialogKind::Open => Dialog::open(shared),
            DialogKind::SaveAs => Dialog::save_as(shared),
            DialogKind::Export => Dialog::export(shared),
        });
    }
}

enum DialogKind {
    New,
    Open,
    SaveAs,
    Export,
}
