//! Read-only inventory and slot tooltips for the local player.
use crate::wire;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stack {
    pub id: String,
    pub count: u32,
    /// Durability already lost, 0 for an undamaged stack.
    pub damage: u32,
    /// Total durability, 0 for items without durability.
    pub max_damage: u32,
    /// Each pair holds the namespaced enchantment ID and level.
    pub enchantments: Vec<(String, u32)>,
    pub stored_enchantments: Vec<(String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    /// Player inventory in slot order. Slots 0..9 are the hotbar.
    pub slots: Vec<Option<Stack>>,
    /// Helmet, chestplate, leggings, boots.
    pub armor: [Option<Stack>; 4],
    pub offhand: Option<Stack>,
    pub selected_hotbar: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Menu {
    /// Server menu type, when supplied.
    pub kind: Option<String>,
    /// Visible slots in display order, with IDs local to this menu.
    pub slots: Vec<(u32, Option<Stack>)>,
    pub carried: Option<Stack>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    /// Player inventory index in 0..36, including hotbar indices 0..9.
    Inventory(u8),
    /// Armor index in 0..4, from helmet to boots.
    Armor(u8),
    Offhand,
    /// A visible slot from the current menu's `slots`.
    Menu(u32),
    /// The stack on the cursor of the open inventory or container.
    Carried,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TooltipLine {
    /// Localized, plain text without styled spans.
    pub text: String,
    /// Line color as 0xAARRGGBB.
    pub argb: u32,
}

/// A localized text span with the effective tooltip formatting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TooltipSpan {
    pub text: String,
    /// Text color as 0xAARRGGBB, including the line's alpha.
    pub argb: u32,
    /// Explicit shadow color as 0xAARRGGBB. Zero disables the shadow.
    pub shadow_argb: Option<u32>,
    /// Namespaced font ID, or `None` for the default font.
    pub font: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underlined: bool,
    pub strikethrough: bool,
    pub obfuscated: bool,
}

#[doc(hidden)]
#[derive(Serialize, Deserialize)]
pub enum Query {
    Inventory,
    Menu,
    Tooltip(Slot),
    Components(Slot),
    StyledTooltip(Slot),
}

/// Reads the player's inventory and equipment. None outside a world.
pub fn get() -> Option<Inventory> {
    wire::lookup(wire::INVENTORY_READ, &Query::Inventory).flatten()
}

/// Reads the current inventory or container screen. None when closed.
pub fn menu() -> Option<Menu> {
    wire::lookup(wire::INVENTORY_READ, &Query::Menu).flatten()
}

/// Reads the game's text tooltip for the specified stack. Empty for an
/// unavailable slot. Image components are drawn by the game.
pub fn tooltip(slot: Slot) -> Vec<TooltipLine> {
    wire::lookup(wire::INVENTORY_READ, &Query::Tooltip(slot)).unwrap_or_default()
}

/// Reads up to 128 tooltip lines as ordered text spans, with one vector per
/// line. Inline objects use their text fallback. Call during an SDK callback.
/// An unavailable slot, an unsupported host, or a reply over 256 KiB gives
/// an empty result.
pub fn styled_tooltip(slot: Slot) -> Vec<Vec<TooltipSpan>> {
    wire::lookup(wire::INVENTORY_READ, &Query::StyledTooltip(slot)).unwrap_or_default()
}

/// Reads a stack's component patch as an SNBT compound during an SDK callback.
/// The patch contains stack-specific values and removals. An occupied slot
/// without a patch returns `Some("{}")`. A missing stack, an unsupported host,
/// or a result larger than 256 KiB returns `None`.
pub fn components(slot: Slot) -> Option<String> {
    wire::lookup(wire::INVENTORY_READ, &Query::Components(slot)).flatten()
}
