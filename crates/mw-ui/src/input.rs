/// 界面使用的输入事件。按键映射由客户端完成，界面只认动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Esc：关闭当前界面，或在游戏中打开暂停菜单。
    Escape,
    /// 打开或关闭背包。
    Inventory,
    /// 打开或关闭配方查询。
    Recipes,
    /// 主手和副手互换。
    SwapHands,
    /// 数字键 1 至 9，对应快捷栏。
    Number(u8),
    Left,
    Right,
    Up,
    Down,
    Enter,
    Tab,
    Backspace,
    /// 上一页 / 上一标签页（手柄左肩键）。
    PrevPage,
    /// 下一页 / 下一标签页（手柄右肩键）。
    NextPage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UiEvent {
    Move {
        x: f32,
        y: f32,
    },
    Press {
        button: Button,
        shift: bool,
    },
    Release {
        button: Button,
    },
    /// 左键双击；`shift` 为真时把同类物品全部转移。
    DoubleClick {
        shift: bool,
    },
    Scroll(i32),
    Key(Key),
    Char(char),
}

/// 是不是一次左键按下。
pub(crate) fn is_left_press(ev: &UiEvent) -> bool {
    matches!(
        ev,
        UiEvent::Press {
            button: Button::Left,
            ..
        }
    )
}
