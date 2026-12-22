//! The pieces of Create's GUI sheets that the clipboard, schematic, stock ticker, requester and toolbox screens draw
//! (`AllGuiTextures`, `AllIcons`); the layout lives in each screen's rules. Same rules as `gui_textures`: the sheets are Create's
//! art, copied from the player's jar at staging (`tools/gui_assets.py`), never committed.

use super::gui_textures::{gui, icon, Gui};

// --- Clipboard ---------------------------------------------------------------------------------------------------
pub const CLIPBOARD: Gui = gui("clipboard", 0, 0, 256, 256);
pub const CLIPBOARD_ADDRESS: Gui = gui("widgets", 116, 7, 8, 8);
pub const CLIPBOARD_ADDRESS_INACTIVE: Gui = gui("widgets", 125, 7, 8, 8);
pub const I_CLEAR_CHECKED: Gui = icon(4, 7);

// --- Schematic table and cannon ----------------------------------------------------------------------------------
pub const SCHEMATIC: Gui = gui("schematics", 10, 8, 192, 123);
pub const SCHEMATIC_TITLE: Gui = gui("schematics_2", 0, 0, 205, 15);
pub const SCHEMATIC_SLOT: Gui = gui("widgets", 54, 0, 16, 16);
pub const SCHEMATIC_PROMPT: Gui = gui("schematics_2", 0, 0, 213, 79);
pub const SCHEMATIC_TABLE: Gui = gui("schematics", 10, 139, 214, 85);
pub const SCHEMATIC_TABLE_PROGRESS: Gui = gui("schematics", 10, 224, 84, 16);
pub const SCHEMATICANNON_TOP: Gui = gui("schematics_2", 0, 77, 213, 42);
pub const SCHEMATICANNON_BOTTOM: Gui = gui("schematics_2", 0, 119, 213, 99);
pub const SCHEMATICANNON_PROGRESS: Gui = gui("schematics_2", 76, 239, 114, 16);
pub const SCHEMATICANNON_CHECKLIST_PROGRESS: Gui = gui("schematics_2", 191, 240, 16, 14);
pub const SCHEMATICANNON_HIGHLIGHT: Gui = gui("schematics_2", 1, 229, 26, 26);
pub const SCHEMATICANNON_FUEL: Gui = gui("schematics_2", 28, 222, 47, 16);
pub const SCHEMATICANNON_FUEL_CREATIVE: Gui = gui("schematics_2", 28, 239, 47, 16);
pub const I_PLAY: Gui = icon(0, 5);
pub const I_PAUSE: Gui = icon(1, 5);
pub const I_STOP: Gui = icon(2, 5);
pub const I_DONT_REPLACE: Gui = icon(0, 2);
pub const I_REPLACE_SOLID: Gui = icon(1, 2);
pub const I_REPLACE_ANY: Gui = icon(2, 2);
pub const I_REPLACE_EMPTY: Gui = icon(3, 2);
pub const I_SKIP_MISSING: Gui = icon(1, 3);
pub const I_SKIP_BLOCK_ENTITIES: Gui = icon(2, 3);
pub const I_REFRESH: Gui = icon(3, 1);
pub const I_OPEN_FOLDER: Gui = icon(2, 1);
pub const I_CONFIRM: Gui = icon(0, 1);
pub const I_TRASH: Gui = icon(1, 0);
pub const I_ADD: Gui = icon(0, 0);

// --- Stock Keeper -------------------------------------------------------------------------------------------------
pub const STOCK_KEEPER_REQUEST_HEADER: Gui = gui("stock_keeper", 0, 0, 256, 36);
pub const STOCK_KEEPER_REQUEST_BODY: Gui = gui("stock_keeper", 0, 48, 256, 20);
pub const STOCK_KEEPER_REQUEST_FOOTER: Gui = gui("stock_keeper", 0, 80, 256, 80);
pub const STOCK_KEEPER_REQUEST_SEARCH: Gui = gui("stock_keeper", 57, 17, 142, 18);
pub const STOCK_KEEPER_REQUEST_LOCKED: Gui = gui("stock_keeper", 16, 176, 15, 16);
pub const STOCK_KEEPER_REQUEST_UNLOCKED: Gui = gui("stock_keeper", 32, 176, 15, 16);
pub const STOCK_KEEPER_REQUEST_BANNER_L: Gui = gui("stock_keeper", 64, 228, 8, 16);
pub const STOCK_KEEPER_REQUEST_BANNER_M: Gui = gui("stock_keeper", 73, 228, 1, 16);
pub const STOCK_KEEPER_REQUEST_BANNER_R: Gui = gui("stock_keeper", 75, 228, 8, 16);
pub const STOCK_KEEPER_CATEGORY_HIDDEN: Gui = gui("stock_keeper", 143, 176, 8, 8);
pub const STOCK_KEEPER_CATEGORY_SHOWN: Gui = gui("stock_keeper", 151, 176, 8, 8);
pub const STOCK_KEEPER_REQUEST_SLOT: Gui = gui("stock_keeper", 32, 200, 18, 18);
pub const STOCK_KEEPER_REQUEST_SEND_HOVER: Gui = gui("stock_keeper", 55, 200, 80, 20);
pub const STOCK_KEEPER_REQUEST_SCROLL_TOP: Gui = gui("stock_keeper", 219, 192, 5, 4);
pub const STOCK_KEEPER_REQUEST_SCROLL_PAD: Gui = gui("stock_keeper", 219, 196, 5, 1);
pub const STOCK_KEEPER_REQUEST_SCROLL_MID: Gui = gui("stock_keeper", 219, 197, 5, 9);
pub const STOCK_KEEPER_REQUEST_SCROLL_BOT: Gui = gui("stock_keeper", 219, 207, 5, 5);
pub const STOCK_KEEPER_REQUEST_BG: Gui = gui("stock_keeper", 37, 48, 182, 20);
pub const NUMBERS: Gui = gui("stock_keeper", 48, 176, 5, 8);

// --- Stock Keeper category editor ----------------------------------------------------------------------------------
pub const STOCK_KEEPER_CATEGORY: Gui = gui("stock_keeper_categories", 32, 32, 192, 20);
pub const STOCK_KEEPER_CATEGORY_SAYS: Gui = gui("stock_keeper_categories", 238, 86, 14, 20);
pub const STOCK_KEEPER_CATEGORY_HEADER: Gui = gui("stock_keeper_categories", 32, 0, 192, 18);
pub const STOCK_KEEPER_CATEGORY_EDIT: Gui = gui("stock_keeper_categories", 32, 208, 192, 38);
pub const STOCK_KEEPER_CATEGORY_FOOTER: Gui = gui("stock_keeper_categories", 32, 79, 200, 33);
pub const STOCK_KEEPER_CATEGORY_NEW: Gui = gui("stock_keeper_categories", 38, 127, 27, 18);
pub const STOCK_KEEPER_CATEGORY_ENTRY: Gui = gui("stock_keeper_categories", 38, 159, 171, 18);
pub const STOCK_KEEPER_CATEGORY_UP: Gui = gui("stock_keeper_categories", 211, 160, 8, 8);
pub const STOCK_KEEPER_CATEGORY_DOWN: Gui = gui("stock_keeper_categories", 211, 169, 8, 8);

// --- Redstone Requester -------------------------------------------------------------------------------------------
pub const REDSTONE_REQUESTER: Gui = gui("requester", 16, 16, 232, 120);
pub const I_PARTIAL_REQUESTS: Gui = icon(2, 12);
pub const I_FULL_REQUESTS: Gui = icon(3, 12);

// --- Toolbox ------------------------------------------------------------------------------------------------------
pub const TOOLBOX: Gui = gui("toolbox", 0, 0, 188, 171);

// --- Toolbox radial menu (`RadialToolboxMenu`, `ToolboxHandlerClient.renderOverlay`) -----------------------------------
pub const TOOLBELT_SLOT: Gui = gui("widgets", 0, 68, 22, 22);
pub const TOOLBELT_SLOT_HIGHLIGHT: Gui = gui("widgets", 27, 67, 24, 24);
pub const TOOLBELT_MAIN_SLOT: Gui = gui("widgets", 0, 97, 24, 24);
pub const TOOLBELT_EMPTY_SLOT: Gui = gui("widgets", 27, 98, 22, 22);
pub const TOOLBELT_INACTIVE_SLOT: Gui = gui("widgets", 52, 98, 22, 22);
pub const TOOLBELT_HOTBAR_OFF: Gui = gui("widgets", 0, 130, 20, 24);
pub const TOOLBELT_HOTBAR_ON: Gui = gui("widgets", 20, 130, 20, 24);
pub const TOOLBELT_SELECTED_OFF: Gui = gui("widgets", 0, 155, 22, 22);
pub const TOOLBELT_SELECTED_ON: Gui = gui("widgets", 22, 155, 22, 22);
pub const I_TOOLBOX: Gui = icon(11, 3);
pub const I_FLIP: Gui = icon(8, 4);
pub const I_DISABLE: Gui = icon(8, 10);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_sit_where_create_puts_them() {
        assert_eq!((I_CLEAR_CHECKED.u, I_CLEAR_CHECKED.v), (64, 112));
        assert_eq!((I_PLAY.u, I_PLAY.v), (0, 80));
        assert_eq!((I_STOP.u, I_STOP.v), (32, 80));
        assert_eq!((I_SKIP_MISSING.u, I_SKIP_MISSING.v), (16, 48));
        assert_eq!((I_REPLACE_ANY.u, I_REPLACE_ANY.v), (32, 32));
    }
}
