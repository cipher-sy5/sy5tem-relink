//! relink-settings: choose what each button of the Xiaomi RC003 remote does.
//!
//! Edits relinkd's key map (`~/.config/relink/keys.json`, crate relink-keys);
//! relinkd picks up a saved file at the next press, without a restart.

mod omarchy;
mod remote;
mod strings;

use std::fmt;
use std::path::PathBuf;
use std::process::Command;

use iced::widget::{button, canvas, checkbox, column, container, pick_list, row, scrollable, space, text, text_input};
use iced::window::settings::PlatformSpecific;
use iced::{Alignment, Element, Length, Size, Theme, window};
use relink_keys::{Action, Binding, Button, Keymap, Modifier, NAMED_KEYS};

use strings::{Kind, Strings};

pub fn main() -> iced::Result {
    iced::application(Settings::new, Settings::update, Settings::view)
        .title(|settings: &Settings| settings.strings.title().to_owned())
        .theme(|settings: &Settings| settings.theme.clone())
        .window(window::Settings {
            size: Size::new(900.0, 640.0),
            min_size: Some(Size::new(640.0, 560.0)),
            platform_specific: PlatformSpecific { application_id: "relink-settings".into(), ..Default::default() },
            ..Default::default()
        })
        .run()
}

#[derive(Debug, Clone)]
pub enum Message {
    Select(Button),
    Kind(Kind),
    Key(String),
    Modifier(Modifier, bool),
    Command(String),
    Repeat(bool),
    Save,
    Discard,
    Defaults,
}

struct Settings {
    path: PathBuf,
    /// As on disk.
    saved: Keymap,
    /// As edited; only valid bindings get here.
    keymap: Keymap,
    selected: Button,
    /// The selected button's binding as edited, which may be invalid for a
    /// moment (an empty command).
    draft: Binding,
    invalid: Option<String>,
    /// The outcome of the last save, or why the file could not be read.
    notice: Option<String>,
    strings: Strings,
    theme: Theme,
    relinkd_running: bool,
    key_names: Vec<String>,
}

impl Settings {
    fn new() -> Settings {
        let strings = Strings { chinese: omarchy::chinese() };
        let path = Keymap::path();
        let (saved, notice) = match Keymap::load(&path) {
            Ok(keymap) => (keymap, None),
            Err(error) => (Keymap::default(), Some(format!("{} {error:#}", strings.broken_file()))),
        };
        let relinkd_running = Command::new("systemctl")
            .args(["--user", "--quiet", "is-active", "relinkd.service"])
            .status()
            .is_ok_and(|status| status.success());
        let key_names = NAMED_KEYS
            .iter()
            .map(|name| name.to_string())
            .chain(('a'..='z').chain('0'..='9').map(String::from))
            .collect();
        let mut settings = Settings {
            path,
            keymap: saved.clone(),
            saved,
            selected: Button::Ok,
            draft: Binding { action: Action::None, repeat: false },
            invalid: None,
            notice,
            strings,
            theme: omarchy::theme(),
            relinkd_running,
            key_names,
        };
        settings.select(Button::Ok);
        settings
    }

    fn select(&mut self, button: Button) {
        self.selected = button;
        self.draft = self.keymap.get(button).cloned().unwrap_or(Binding { action: Action::None, repeat: false });
        self.invalid = None;
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Select(button) => return self.select(button),
            Message::Kind(kind) => {
                self.draft.action = match kind {
                    Kind::None => Action::None,
                    Kind::Key => Action::Key { key: "Return".into(), mods: Vec::new() },
                    Kind::PreviousAgent => Action::PreviousAgent,
                    Kind::NextAgent => Action::NextAgent,
                    Kind::Command => Action::Command { command: String::new() },
                    Kind::MouseMode => Action::MouseMode,
                };
                if !matches!(kind, Kind::Key) {
                    self.draft.repeat = false;
                }
            }
            Message::Key(name) => {
                if let Action::Key { key, .. } = &mut self.draft.action {
                    *key = name;
                }
            }
            Message::Modifier(modifier, held) => {
                if let Action::Key { mods, .. } = &mut self.draft.action {
                    mods.retain(|m| *m != modifier);
                    if held {
                        mods.push(modifier);
                    }
                    mods.sort_by_key(|m| Modifier::ALL.iter().position(|o| o == m));
                }
            }
            Message::Command(text) => {
                if let Action::Command { command } = &mut self.draft.action {
                    *command = text;
                }
            }
            Message::Repeat(repeat) => self.draft.repeat = repeat,
            Message::Save => {
                self.notice = Some(match self.keymap.save(&self.path) {
                    Ok(()) => {
                        self.saved = self.keymap.clone();
                        self.strings.saved().to_owned()
                    }
                    Err(error) => format!("{error:#}"),
                });
                return;
            }
            Message::Discard => {
                self.keymap = self.saved.clone();
                self.notice = None;
                return self.select(self.selected);
            }
            Message::Defaults => {
                self.keymap = Keymap::default();
                self.notice = None;
                return self.select(self.selected);
            }
        }
        // An edit of the selected button.
        self.notice = None;
        self.invalid = self.keymap.set(self.selected, self.draft.clone()).err().map(|error| format!("{error:#}"));
    }

    fn view(&self) -> Element<'_, Message> {
        let s = self.strings;
        let header = row![
            text(s.title()).size(24),
            space().width(Length::Fill),
            text(s.relinkd_running(self.relinkd_running)).size(13),
        ]
        .align_y(Alignment::Center);

        let picture = canvas(remote::Remote { keymap: &self.keymap, selected: self.selected })
            .width(remote::WIDTH)
            .height(remote::HEIGHT);

        let body = row![
            column![picture, text(s.hint()).size(12).width(remote::WIDTH)].spacing(8),
            column![self.editor(), self.overview()].spacing(24).width(Length::Fill),
        ]
        .spacing(32);

        let dirty = self.keymap != self.saved;
        let status = match (&self.notice, dirty) {
            (Some(notice), _) => notice.as_str(),
            (None, true) => s.unsaved(),
            (None, false) => "",
        };
        let footer = row![
            button(s.save())
                .style(button::primary)
                .on_press_maybe((dirty && self.invalid.is_none()).then_some(Message::Save)),
            button(s.discard()).style(button::secondary).on_press_maybe(dirty.then_some(Message::Discard)),
            button(s.defaults())
                .style(button::secondary)
                .on_press_maybe((self.keymap != Keymap::default()).then_some(Message::Defaults)),
            text(status).size(13),
            space().width(Length::Fill),
            text(self.path.display().to_string()).size(11),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        column![header, scrollable(body).spacing(12).height(Length::Fill), footer]
            .spacing(20)
            .padding(24)
            .into()
    }

    /// What the selected button does, with the controls to change it.
    fn editor(&self) -> Element<'_, Message> {
        let s = self.strings;
        let heading = text(s.button(self.selected)).size(20);
        if !self.selected.configurable() {
            return column![heading, text(s.voice_fixed())].spacing(12).into();
        }

        let kinds: Vec<KindOption> = Kind::ALL.iter().map(|&kind| KindOption { kind, strings: s }).collect();
        let current = KindOption { kind: Kind::of(&self.draft.action), strings: s };
        let mut editor = column![
            heading,
            row![
                text(s.action()).width(90),
                pick_list(kinds, Some(current), |option: KindOption| Message::Kind(option.kind)).width(260),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12);

        match &self.draft.action {
            Action::Key { key, mods } => {
                let mut names = self.key_names.clone();
                if !names.contains(key) {
                    names.push(key.clone());
                }
                editor = editor.push(
                    row![text(s.key()).width(90), pick_list(names, Some(key.clone()), Message::Key).width(260)]
                        .align_y(Alignment::Center),
                );
                let boxes = Modifier::ALL.iter().map(|&modifier| {
                    checkbox(mods.contains(&modifier))
                        .label(modifier.hyprland())
                        .on_toggle(move |held| Message::Modifier(modifier, held))
                        .into()
                });
                editor = editor.push(
                    row![text(s.held_with()).width(90), row(boxes).spacing(16)].align_y(Alignment::Center),
                );
            }
            Action::Command { command } => {
                editor = editor.push(
                    row![
                        text(s.command()).width(90),
                        text_input(s.command_example(), command).on_input(Message::Command).width(Length::Fill),
                    ]
                    .align_y(Alignment::Center),
                );
            }
            Action::MouseMode => editor = editor.push(text(s.mouse_layer())),
            _ => {}
        }
        if !matches!(self.draft.action, Action::None | Action::MouseMode) {
            editor = editor.push(checkbox(self.draft.repeat).label(s.repeat()).on_toggle(Message::Repeat));
        }
        if let Some(invalid) = &self.invalid {
            editor = editor.push(text(invalid.as_str()).style(text::danger));
        }
        container(editor).padding(16).style(container::rounded_box).width(Length::Fill).into()
    }

    /// Every button and what it does; clicking one selects it.
    fn overview(&self) -> Element<'_, Message> {
        let s = self.strings;
        let lines = Button::ALL.iter().map(|&b| {
            let binding = self.keymap.get(b);
            let line = row![
                text(s.button(b)).width(90),
                text(s.describe(binding.map(|binding| &binding.action), binding.is_some_and(|binding| binding.repeat))),
            ];
            button(line)
                .style(if b == self.selected { button::primary } else { button::text })
                .width(Length::Fill)
                .on_press(Message::Select(b))
                .into()
        });
        column![text(s.all_buttons()).size(16), column(lines).spacing(2)].spacing(8).into()
    }
}

/// An entry of the action picker, labelled in the window's language.
#[derive(Debug, Clone, Copy)]
struct KindOption {
    kind: Kind,
    strings: Strings,
}

impl PartialEq for KindOption {
    fn eq(&self, other: &KindOption) -> bool {
        self.kind == other.kind
    }
}

impl fmt::Display for KindOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.strings.kind(self.kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_then_save() {
        let directory = std::env::temp_dir().join(format!("relink-settings-test-{}", std::process::id()));
        let mut settings = Settings::new();
        settings.path = directory.join("keys.json");
        settings.saved = Keymap::default();
        settings.keymap = Keymap::default();

        settings.update(Message::Select(Button::Tv));
        settings.update(Message::Kind(Kind::Command));
        assert!(settings.invalid.is_some(), "an empty command is not saved");
        assert_eq!(settings.keymap, Keymap::default());
        settings.update(Message::Command("omarchy menu".into()));
        assert!(settings.invalid.is_none());

        settings.update(Message::Select(Button::Menu));
        settings.update(Message::Kind(Kind::Key));
        settings.update(Message::Key("c".into()));
        settings.update(Message::Modifier(Modifier::Shift, true));
        settings.update(Message::Modifier(Modifier::Ctrl, true));

        settings.update(Message::Select(Button::Voice));
        settings.update(Message::Save);
        let saved = Keymap::load(&settings.path).unwrap();
        assert_eq!(saved.get(Button::Tv).unwrap().action, Action::Command { command: "omarchy menu".into() });
        assert_eq!(
            saved.get(Button::Menu).unwrap().action,
            Action::Key { key: "c".into(), mods: vec![Modifier::Ctrl, Modifier::Shift] }
        );
        assert_eq!(saved.get(Button::Ok), Keymap::default().get(Button::Ok));

        settings.update(Message::Defaults);
        settings.update(Message::Discard);
        assert_eq!(settings.keymap, saved, "discard goes back to the saved file");
        std::fs::remove_dir_all(directory).unwrap();
    }
}
