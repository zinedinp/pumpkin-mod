//! Building a panel's content op by op.

use crate::panel::{
    Content, CycleOp, FieldOp, FillOp, ItemOp, KeyBinding, KeyWhen, Op, Region, SpriteOp, TextOp,
    TextureOp, TooltipOp,
};
use crate::stack::ItemStack;
use crate::types::{Align, Rect};

/// Collects ops, regions and keys, then [`Self::build`]s the content.
#[derive(Default)]
pub struct PanelBuilder {
    ops: Vec<Op>,
    regions: Vec<Region>,
    keys: Vec<KeyBinding>,
    modal: bool,
}

/// A rect from `x, y, width, height`.
#[must_use]
pub const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect { x, y, width, height }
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
        self.op(Op::Item(ItemOp { stack, x, y, decorations: true, tooltip: true, extra: Vec::new() }))
    }

    /// Items that take turns every second.
    pub fn cycle(&mut self, stacks: Vec<ItemStack>, x: f32, y: f32, extra: Vec<String>) -> &mut Self {
        self.op(Op::Cycle(CycleOp { stacks, x, y, period: 20, tooltip: true, extra }))
    }

    pub fn sprite(&mut self, sprite: &str, rect: Rect) -> &mut Self {
        self.op(Op::Sprite(SpriteOp { sprite: sprite.to_owned(), rect }))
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

    /// Clicks (and with `scroll` the wheel) inside `rect` come as `id`;
    /// a later region over the same spot wins.
    pub fn region(&mut self, id: u32, rect: Rect, scroll: bool) -> &mut Self {
        self.regions.push(Region { id, rect, scroll, hover: None });
        self
    }

    /// [`Self::region`], filled with `color` (ARGB) while the mouse is over it.
    pub fn highlighted_region(&mut self, id: u32, rect: Rect, scroll: bool, color: u32) -> &mut Self {
        self.regions.push(Region { id, rect, scroll, hover: Some(color) });
        self
    }

    pub fn key(&mut self, key: &str, control: bool, when: KeyWhen) -> &mut Self {
        self.keys.push(KeyBinding { key: key.to_owned(), control, when });
        self
    }

    /// Takes every click and key while shown.
    pub fn modal(&mut self) -> &mut Self {
        self.modal = true;
        self
    }

    #[must_use]
    pub fn build(&mut self) -> Content {
        Content {
            ops: std::mem::take(&mut self.ops),
            regions: std::mem::take(&mut self.regions),
            keys: std::mem::take(&mut self.keys),
            modal: std::mem::take(&mut self.modal),
        }
    }
}
