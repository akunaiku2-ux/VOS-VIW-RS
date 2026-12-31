//! Peta pintasan keyboard (master §5.16). Tabel dan aturannya murni dan diuji;
//! dispatch ke aksi dilakukan di `ui::app`.
//!
//! Aturan: tombol satu huruf nonaktif saat input teks memegang fokus. `Esc`
//! selalu aktif. `R` memutar kanvas 90° searah jarum jam, `Shift+R` berlawanan.

use egui::Key;

/// Aksi yang bisa dipicu lewat keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    OpenFile,
    Import,
    Export,
    Search,
    ResetView,
    ZoomIn,
    ZoomOut,
    RotateCw,
    RotateCcw,
    Ego,
    PathPicker,
    Escape,
}

/// Satu pintasan: kombinasi tombol, aksi, dan label teks untuk bantuan.
#[derive(Debug, Clone, Copy)]
pub struct Binding {
    pub action: Action,
    /// `true` bila memakai Ctrl (Command) sebagai pengubah.
    pub command: bool,
    /// `true` bila memakai Shift sebagai pengubah.
    pub shift: bool,
    pub key: Key,
    /// Nonaktif saat input teks berfokus (tombol satu huruf).
    pub text_sensitive: bool,
    /// Tampilan kombinasi tombol, mis. "Ctrl+O".
    pub label: &'static str,
    /// Kunci i18n untuk deskripsi aksi.
    pub desc_key: &'static str,
}

/// Seluruh pintasan. Urutan menentukan prioritas bila ada tombol tumpang tindih.
/// `rustfmt::skip`: satu baris per pintasan agar tabel mudah dibaca.
#[rustfmt::skip]
pub const BINDINGS: &[Binding] = &[
    Binding { action: Action::OpenFile, command: true, shift: false, key: Key::O, text_sensitive: false, label: "Ctrl+O", desc_key: "shortcuts.open" },
    Binding { action: Action::Import, command: true, shift: false, key: Key::I, text_sensitive: false, label: "Ctrl+I", desc_key: "shortcuts.import" },
    Binding { action: Action::Export, command: true, shift: false, key: Key::E, text_sensitive: false, label: "Ctrl+E", desc_key: "shortcuts.export" },
    Binding { action: Action::Search, command: true, shift: false, key: Key::F, text_sensitive: false, label: "Ctrl+F", desc_key: "shortcuts.search" },
    Binding { action: Action::ResetView, command: true, shift: false, key: Key::Num0, text_sensitive: false, label: "Ctrl+0", desc_key: "shortcuts.reset_view" },
    Binding { action: Action::ZoomIn, command: true, shift: false, key: Key::Plus, text_sensitive: false, label: "Ctrl+Plus", desc_key: "shortcuts.zoom_in" },
    Binding { action: Action::ZoomIn, command: true, shift: false, key: Key::Equals, text_sensitive: false, label: "Ctrl+=", desc_key: "shortcuts.zoom_in" },
    Binding { action: Action::ZoomOut, command: true, shift: false, key: Key::Minus, text_sensitive: false, label: "Ctrl+Minus", desc_key: "shortcuts.zoom_out" },
    Binding { action: Action::RotateCw, command: false, shift: false, key: Key::R, text_sensitive: true, label: "R", desc_key: "shortcuts.rotate" },
    Binding { action: Action::RotateCcw, command: false, shift: true, key: Key::R, text_sensitive: true, label: "Shift+R", desc_key: "shortcuts.rotate_back" },
    Binding { action: Action::Ego, command: false, shift: false, key: Key::E, text_sensitive: true, label: "E", desc_key: "shortcuts.ego" },
    Binding { action: Action::PathPicker, command: false, shift: false, key: Key::P, text_sensitive: true, label: "P", desc_key: "shortcuts.path" },
    Binding { action: Action::Escape, command: false, shift: false, key: Key::Escape, text_sensitive: false, label: "Esc", desc_key: "shortcuts.escape" },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn no_two_bindings_share_a_key_combination() {
        let mut seen = HashSet::new();
        for b in BINDINGS {
            let combo = (b.command, b.shift, format!("{:?}", b.key));
            assert!(seen.insert(combo), "pintasan ganda: {}", b.label);
        }
    }

    #[test]
    fn single_letter_keys_are_inactive_while_typing() {
        for b in BINDINGS
            .iter()
            .filter(|b| !b.command && b.action != Action::Escape)
        {
            assert!(
                b.text_sensitive,
                "{} harus nonaktif saat input fokus",
                b.label
            );
        }
    }

    #[test]
    fn escape_and_command_shortcuts_stay_active_while_typing() {
        for b in BINDINGS {
            if b.command || b.action == Action::Escape {
                assert!(!b.text_sensitive, "{} tidak boleh nonaktif", b.label);
            }
        }
    }

    #[test]
    fn every_action_has_a_binding_and_label() {
        use Action::*;
        for action in [
            OpenFile, Import, Export, Search, ResetView, ZoomIn, ZoomOut, RotateCw, RotateCcw, Ego,
            PathPicker, Escape,
        ] {
            let found = BINDINGS.iter().find(|b| b.action == action);
            let b = found.unwrap_or_else(|| panic!("tanpa pintasan: {action:?}"));
            assert!(!b.label.is_empty() && !b.desc_key.is_empty());
        }
    }

    #[test]
    fn rotation_uses_r_and_shift_r_and_is_text_sensitive() {
        let cw = BINDINGS
            .iter()
            .find(|b| b.action == Action::RotateCw)
            .expect("cw");
        let ccw = BINDINGS
            .iter()
            .find(|b| b.action == Action::RotateCcw)
            .expect("ccw");
        assert_eq!((cw.key, cw.shift, cw.command), (Key::R, false, false));
        assert_eq!((ccw.key, ccw.shift, ccw.command), (Key::R, true, false));
        assert!(cw.text_sensitive && ccw.text_sensitive);
    }
}
