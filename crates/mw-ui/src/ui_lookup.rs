//! 查询栏和配方窗口的事件分发与叠画。

use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::inventory_screen::fill::FillState;
use crate::lookup_dock::Placement;
use crate::machine::MachineModel;
use crate::recipe_window::{Hit, Page};
use crate::theme::SCRIM;
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;

/// 配方窗口能用的空当：查询栏左边。
fn area(place: Placement, size: (f32, f32)) -> Rect {
    Rect::new(0.0, 0.0, place.rect.x - 4.0, size.1)
}

impl Ui {
    /// 背包界面里这页每张卡的“摆进合成格”状态。
    fn fill_states(&self, data: &Data, player: &PlayerInv, page: &Page) -> Vec<Option<FillState>> {
        // 编码终端里任何查得到的配方都能填成工艺卡。
        if matches!(self.screen, Screen::Pattern(_)) {
            let ready = |c: &crate::recipe_window::Card| {
                let known = data.recipes.get(c.recipe.as_ref()?);
                known.map(|_| FillState::Ready)
            };
            return page.cards.iter().map(ready).collect();
        }
        let Screen::Inventory(s) = &self.screen else {
            return Vec::new();
        };
        page.cards
            .iter()
            .map(|c| {
                let recipe = data.recipes.get(c.recipe.as_ref()?)?;
                s.fill_state(player, recipe)
            })
            .collect()
    }

    /// 配方窗口开着时的输入。返回 `None` 表示它不要，交给查询栏。
    fn window_event(
        &mut self,
        place: Placement,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Option<Vec<UiAction>> {
        if !self.dock.window.is_open() {
            return None;
        }
        let page = self.dock.window.page(data, &player.inv, &self.dock.book)?;
        if *ev == UiEvent::Key(Key::Tab) && !self.dock.focus {
            self.dock.push_sound(UiSound::Click);
            self.open_flow_from_window(data);
            return Some(vec![]);
        }
        let area = area(place, self.size);
        let at = self.dock.pointer;
        let hit = self.dock.window.hit(area, &page, at);
        let in_dock = place.rect.contains(at.0, at.1) || place.mark.contains(at.0, at.1);
        match *ev {
            UiEvent::Key(Key::Escape | Key::Inventory) if !self.dock.focus => {
                self.dock.window.close();
                self.dock.push_sound(UiSound::Back);
            }
            UiEvent::Key(Key::Backspace) if !self.dock.focus => {
                self.dock.window.go_back();
                self.dock.push_sound(UiSound::Back);
            }
            UiEvent::Key(Key::PrevPage | Key::Left) => {
                self.dock.window.act(&Hit::Page(-1), false, &page);
            }
            UiEvent::Key(Key::NextPage | Key::Right) => {
                self.dock.window.act(&Hit::Page(1), false, &page);
            }
            UiEvent::Key(Key::Recipes) if !self.dock.focus => match &hit {
                Some(Hit::Cell(c)) => {
                    let before = self.dock.window.target().cloned();
                    self.dock.window.follow(c, false);
                    // 已经在看它的做法：换看用途。
                    if self.dock.window.target().cloned() == before {
                        self.dock.window.follow(c, true);
                    }
                }
                _ => return None,
            },
            _ if in_dock => return None,
            UiEvent::Scroll(d) if hit.is_some() => {
                self.dock.window.act(&Hit::Page(d.signum()), false, &page);
            }
            UiEvent::Press { button, .. } => {
                self.dock.focus = false;
                let uses = button == Button::Right;
                match hit {
                    Some(Hit::Plus(i)) => return Some(self.fill_card(&page, i, data, player)),
                    Some(Hit::Flow) => {
                        self.dock.push_sound(UiSound::Click);
                        self.open_flow_from_window(data);
                    }
                    Some(hit) => self.dock.window.act(&hit, uses, &page),
                    None => {
                        self.dock.window.close();
                        self.dock.push_sound(UiSound::Back);
                    }
                }
            }
            UiEvent::Move { .. } | UiEvent::Char(_) => return None,
            _ => {}
        }
        Some(vec![])
    }

    fn fill_card(
        &mut self,
        page: &Page,
        i: usize,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let recipe = page.cards.get(i).and_then(|c| c.recipe.as_ref());
        let recipe = recipe.and_then(|id| data.recipes.get(id));
        if let (Screen::Pattern(s), Some(recipe)) = (&mut self.screen, recipe) {
            self.dock.window.close();
            return s.fill_recipe(recipe);
        }
        let (Screen::Inventory(s), Some(recipe)) = (&mut self.screen, recipe) else {
            return vec![];
        };
        if s.fill_state(player, recipe) != Some(FillState::Ready) {
            return vec![];
        }
        // 摆完就收起窗口，看得到合成格。
        self.dock.window.close();
        s.fill(data, player, recipe)
    }

    /// `machine` 仅在机器界面打开时使用。
    pub fn event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&mut dyn MachineModel>,
    ) -> Vec<UiAction> {
        if let Some(flow) = self.flow.as_mut() {
            let close = flow.event(ev, &player.inv);
            let sounds = flow.take_sounds();
            self.sounds.extend(sounds);
            if close {
                self.flow = None;
            }
            return vec![];
        }
        let Some(place) = self.placement() else {
            self.dock.focus = false;
            self.dock.window.close();
            return self.screen_event(ev, data, player, machine);
        };
        if let UiEvent::Move { x, y } = *ev {
            self.dock.pointer = (x, y);
        }
        let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
        let scoped_data = Data {
            items: data.items,
            recipes: &scoped,
        };
        if let Some(actions) = self.window_event(place, ev, &scoped_data, player) {
            self.drain_dock_sounds(&actions);
            return actions;
        }
        let open = self.dock.window.is_open();
        if *ev == UiEvent::Key(Key::Recipes) && !self.dock.focus && !open {
            if let Some(item) = self.hovered(data, player, machine.as_deref()) {
                self.dock.look_up(item);
                let sounds = self.dock.take_sounds();
                if sounds.is_empty() {
                    self.push_sound(UiSound::Click);
                } else {
                    self.sounds.extend(sounds);
                }
                return vec![];
            }
        }
        let marks = &mut self.settings.bookmarks;
        let before = marks.len();
        match self.dock.event(place, ev, data.items, marks) {
            Some(mut actions) => {
                if self.settings.bookmarks.len() != before {
                    actions.push(UiAction::SettingsChanged(Box::new(self.settings.clone())));
                }
                self.drain_dock_sounds(&actions);
                actions
            }
            None => {
                let ev = match *ev {
                    // 配方窗口盖着时，下面的窗口不再跟着指针出提示。
                    UiEvent::Move { .. } if open => UiEvent::Move {
                        x: -1000.0,
                        y: -1000.0,
                    },
                    // 窗口画在左移后的位置上，指针坐标要换回它自己的坐标。
                    UiEvent::Move { x, y } => UiEvent::Move {
                        x: x - place.shift,
                        y,
                    },
                    other => other,
                };
                self.screen_event(&ev, data, player, machine)
            }
        }
    }

    /// 只画打开的界面，不画快捷栏和准星；支持的窗口旁再叠画查询栏和配方窗口。
    pub fn draw_screen(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        // 流程图盖住整屏。
        if let Some(flow) = &self.flow {
            flow.draw(data.items, &player.inv, out);
            return;
        }
        self.shifted_screen(data, player, machine, out);
        let Some(place) = self.placement() else {
            return;
        };
        let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
        let data = Data {
            items: data.items,
            recipes: &scoped,
        };
        let marks = &self.settings.bookmarks;
        let outer = std::mem::replace(&mut out.look, self.settings.look());
        let page = self.dock.window.page(&data, &player.inv, &self.dock.book);
        if page.is_some() {
            out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        }
        self.dock.draw(place, data.items, marks, out);
        if let Some(page) = &page {
            let tier = page
                .categories
                .get(page.category)
                .and_then(|s| self.dock.book.tier(s));
            let fill = self.fill_states(&data, player, page);
            crate::recipe_window::draw(
                out,
                data.items,
                area(place, self.size),
                page,
                tier,
                &fill,
                self.dock.pointer,
            );
            let area = area(place, self.size);
            self.dock.window.draw_tip(
                data.items,
                area,
                page,
                &fill,
                self.dock.pointer,
                self.size,
                out,
            );
        }
        self.dock.draw_tip(place, data.items, marks, self.size, out);
        out.look = outer;
    }
}
