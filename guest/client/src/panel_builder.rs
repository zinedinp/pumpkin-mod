//! Building a panel's content op by op.

use crate::panel::{
    Content, CycleOp, FieldOp, FillOp, HoverOp, ItemOp, KeyBinding, KeyWhen, Op, ProgressOp,
    NavGroup, Region, SpriteOp, TextOp, TextureOp, TooltipOp,
};
use crate::stack::ItemStack;
use crate::types::{Align, Direction, Rect};

/// Collects ops, regions and keys, then [`Self::build`]s the content.
#[derive(Default)]
pub struct PanelBuilder {
    ops: Vec<Op>,
    regions: Vec<Region>,
    keys: Vec<KeyBinding>,
    modal: bool,
    hides_menu: bool,
}

/// A rect from `x, y, width, height`.
#[must_use]
pub const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

impl PanelBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Any op.
    pub fn op(&mut self, op: Op) -> &mut Self {
        self.ops.push(op);
        self
    }

    /// An item with its count and tooltip.
    pub fn item(&mut self, stack: ItemStack, x: f32, y: f32) -> &mut Self {
        self.op(Op::Item(ItemOp {
            stack,
            x,
            y,
            decorations: true,
            tooltip: true,
            extra: Vec::new(),
        }))
    }

    /// Items that take turns every second.
    pub fn cycle(
        &mut self,
        stacks: Vec<ItemStack>,
        x: f32,
        y: f32,
        extra: Vec<String>,
    ) -> &mut Self {
        self.op(Op::Cycle(CycleOp {
            stacks,
            x,
            y,
            period: 20,
            tooltip: true,
            extra,
        }))
    }

    pub fn sprite(&mut self, sprite: &str, rect: Rect) -> &mut Self {
        self.op(Op::Sprite(SpriteOp {
            sprite: sprite.to_owned(),
            rect,
        }))
    }

    /// A part of a 256x256 texture.
    pub fn texture(&mut self, texture: &str, rect: Rect, uv: Rect) -> &mut Self {
        self.op(Op::Texture(TextureOp {
            texture: texture.to_owned(),
            rect,
            uv,
            texture_width: 256.0,
            texture_height: 256.0,
        }))
    }

    /// Left-aligned text without shadow.
    pub fn text(&mut self, text: &str, x: f32, y: f32, color: u32) -> &mut Self {
        self.op(Op::Text(TextOp {
            text: text.to_owned(),
            x,
            y,
            color,
            shadow: false,
            align: Align::Left,
            max_width: None,
        }))
    }

    pub fn fill(&mut self, rect: Rect, color: u32) -> &mut Self {
        self.op(Op::Fill(FillOp { rect, color }))
    }

    pub fn tooltip(&mut self, rect: Rect, lines: Vec<String>) -> &mut Self {
        self.op(Op::Tooltip(TooltipOp { rect, lines }))
    }

    pub fn field(&mut self, field: u32, rect: Rect) -> &mut Self {
        self.op(Op::Field(FieldOp { field, rect }))
    }

    /// A sprite that fills smoothly over `ticks` from the side `direction` names.
    pub fn progress(
        &mut self,
        sprite: &str,
        rect: Rect,
        direction: Direction,
        ticks: u32,
    ) -> &mut Self {
        self.op(Op::Progress(ProgressOp {
            sprite: sprite.to_owned(),
            rect,
            direction,
            ticks,
            shrink: false,
            steps: Vec::new(),
        }))
    }

    /// The ops `add` makes, drawn only while the mouse is over `region`
    /// (`hovered`) or only while it is not.
    pub fn hover(&mut self, region: u32, hovered: bool, add: impl FnOnce(&mut Self)) -> &mut Self {
        let at = self.ops.len();
        self.ops.push(Op::Hover(HoverOp {
            region,
            hovered,
            count: 0,
        }));
        add(self);
        let count = u32::try_from(self.ops.len() - at - 1).unwrap_or(u32::MAX);
        self.ops[at] = Op::Hover(HoverOp {
            region,
            hovered,
            count,
        });
        self
    }

    /// Clicks (and with `scroll` the wheel) inside `rect` come as `id`;
    /// a later region over the same spot wins.
    pub fn region(&mut self, id: u32, rect: Rect, scroll: bool) -> &mut Self {
        self.regions.push(Region {
            id,
            rect,
            scroll,
            hover: None,
            nav: None,
            nav_skip: false,
        });
        self
    }

    /// [`Self::region`], filled with `color` (ARGB) while the mouse is over it.
    pub fn highlighted_region(
        &mut self,
        id: u32,
        rect: Rect,
        scroll: bool,
        color: u32,
    ) -> &mut Self {
        self.regions.push(Region {
            id,
            rect,
            scroll,
            hover: Some(color),
            nav: None,
            nav_skip: false,
        });
        self
    }

    /// Puts the last region in the keys' and a controller's group `name`, `order`
    /// placing it among the menu's (vanilla's are 0 to 11, Melon's own from 100).
    /// Without, Melon groups regions of one size next to each other on its own.
    pub fn nav_group(&mut self, name: &str, order: i32) -> &mut Self {
        if let Some(region) = self.regions.last_mut() {
            region.nav = Some(NavGroup {
                name: name.to_owned(),
                order,
            });
        }
        self
    }

    /// The keys and a controller pass the last region by; the mouse still clicks it.
    pub fn nav_skip(&mut self) -> &mut Self {
        if let Some(region) = self.regions.last_mut() {
            region.nav_skip = true;
        }
        self
    }

    pub fn key(&mut self, key: &str, control: bool, when: KeyWhen) -> &mut Self {
        self.keys.push(KeyBinding {
            key: key.to_owned(),
            control,
            when,
        });
        self
    }

    /// Takes every click and key while shown.
    pub fn modal(&mut self) -> &mut Self {
        self.modal = true;
        self
    }

    /// Modal, and in place of the open menu: Melon hides it and draws a
    /// screen's background under the panel.
    pub fn hides_menu(&mut self) -> &mut Self {
        self.modal = true;
        self.hides_menu = true;
        self
    }

    #[must_use]
    pub fn build(&mut self) -> Content {
        Content {
            ops: std::mem::take(&mut self.ops),
            regions: std::mem::take(&mut self.regions),
            keys: std::mem::take(&mut self.keys),
            modal: std::mem::take(&mut self.modal),
            hides_menu: std::mem::take(&mut self.hides_menu),
        }
    }
}
