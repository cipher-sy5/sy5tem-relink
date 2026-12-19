//! The window's text in English and Taiwan Traditional Chinese, picked by
//! the Omarchy language.

use relink_keys::{Action, Button};

#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub chinese: bool,
}

impl Strings {
    fn pick(self, english: &'static str, chinese: &'static str) -> &'static str {
        if self.chinese { chinese } else { english }
    }

    pub fn title(self) -> &'static str {
        self.pick("Remote Settings", "遙控器設定")
    }
    pub fn hint(self) -> &'static str {
        self.pick("Click a button on the remote to change what it does.", "點選遙控器上的按鍵，設定它要做什麼。")
    }
    pub fn voice_fixed(self) -> &'static str {
        self.pick(
            "The voice key always dictates: hold to talk, release to paste.",
            "語音鍵固定用來聽寫：按住說話，放開貼上。",
        )
    }
    pub fn action(self) -> &'static str {
        self.pick("Action", "動作")
    }
    pub fn key(self) -> &'static str {
        self.pick("Key", "按鍵")
    }
    pub fn held_with(self) -> &'static str {
        self.pick("Held with", "同時按住")
    }
    pub fn command(self) -> &'static str {
        self.pick("Command", "指令")
    }
    pub fn command_example(self) -> &'static str {
        self.pick("e.g. omarchy audio output volume raise", "例如 omarchy audio output volume raise")
    }
    pub fn repeat(self) -> &'static str {
        self.pick("Repeat while held", "按住時連續觸發")
    }
    pub fn all_buttons(self) -> &'static str {
        self.pick("All buttons", "所有按鍵")
    }
    pub fn save(self) -> &'static str {
        self.pick("Save", "儲存")
    }
    pub fn discard(self) -> &'static str {
        self.pick("Discard changes", "放棄變更")
    }
    pub fn defaults(self) -> &'static str {
        self.pick("Restore defaults", "恢復預設")
    }
    pub fn saved(self) -> &'static str {
        self.pick("Saved. relinkd uses it from the next press.", "已儲存，relinkd 從下一次按鍵開始套用。")
    }
    pub fn unsaved(self) -> &'static str {
        self.pick("Unsaved changes", "有尚未儲存的變更")
    }
    pub fn relinkd_running(self, running: bool) -> &'static str {
        if running {
            self.pick("relinkd is running", "relinkd 執行中")
        } else {
            self.pick("relinkd is not running", "relinkd 沒有在執行")
        }
    }
    pub fn mouse_layer(self) -> &'static str {
        self.pick(
            "In mouse mode the arrows move the pointer, OK clicks, Back right-clicks and Volume ± scroll; the other buttons keep their actions.",
            "滑鼠模式下，方向鍵移動游標，OK 是左鍵、返回是右鍵，音量 ± 捲動；其他按鍵維持原本的功能。",
        )
    }
    pub fn broken_file(self) -> &'static str {
        self.pick(
            "The key map file could not be read; saving replaces it:",
            "按鍵設定檔讀取失敗，儲存會覆蓋它：",
        )
    }

    pub fn button(self, button: Button) -> &'static str {
        match button {
            Button::Power => self.pick("Power", "電源"),
            Button::Voice => self.pick("Voice", "語音"),
            Button::Up => self.pick("Up", "上"),
            Button::Down => self.pick("Down", "下"),
            Button::Left => self.pick("Left", "左"),
            Button::Right => self.pick("Right", "右"),
            Button::Ok => "OK",
            Button::Back => self.pick("Back", "返回"),
            Button::Home => self.pick("Home", "首頁"),
            Button::Menu => self.pick("Menu", "選單"),
            Button::VolumeUp => self.pick("Volume +", "音量 +"),
            Button::VolumeDown => self.pick("Volume −", "音量 −"),
            Button::Tv => "TV",
        }
    }

    pub fn kind(self, kind: Kind) -> &'static str {
        match kind {
            Kind::None => self.pick("Nothing", "不動作"),
            Kind::Key => self.pick("Press a key", "送出按鍵"),
            Kind::PreviousAgent => self.pick("Previous herdr agent", "上一個 herdr agent"),
            Kind::NextAgent => self.pick("Next herdr agent", "下一個 herdr agent"),
            Kind::Command => self.pick("Run a command", "執行指令"),
            Kind::MouseMode => self.pick("Switch mouse mode", "切換滑鼠模式"),
        }
    }

    /// One line for the overview list.
    pub fn describe(self, action: Option<&Action>, repeat: bool) -> String {
        let Some(action) = action else {
            return self.pick("Dictation", "聽寫").into();
        };
        let line = match action {
            Action::Key { key, mods } => {
                let mods: String = mods.iter().map(|m| format!("{}+", m.hyprland())).collect();
                format!("{} {mods}{key}", self.kind(Kind::Key))
            }
            Action::Command { command } => format!("{}: {command}", self.kind(Kind::Command)),
            other => self.kind(Kind::of(other)).into(),
        };
        if repeat { format!("{line} ({})", self.pick("repeats", "連續")) } else { line }
    }
}

/// The kinds of action offered in the picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    None,
    Key,
    PreviousAgent,
    NextAgent,
    Command,
    MouseMode,
}

impl Kind {
    pub const ALL: [Kind; 6] =
        [Kind::None, Kind::Key, Kind::PreviousAgent, Kind::NextAgent, Kind::Command, Kind::MouseMode];

    pub fn of(action: &Action) -> Kind {
        match action {
            Action::None => Kind::None,
            Action::Key { .. } => Kind::Key,
            Action::PreviousAgent => Kind::PreviousAgent,
            Action::NextAgent => Kind::NextAgent,
            Action::Command { .. } => Kind::Command,
            Action::MouseMode => Kind::MouseMode,
        }
    }
}
