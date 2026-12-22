//! Create's GUI textures for the item screens (filters, Linked Controller) and the Sequenced Gearshift screen
//! (`AllGuiTextures` `FILTER`, `ATTRIBUTE_FILTER`, `PACKAGE_FILTER`, `PLAYER_INVENTORY`, `LINKED_CONTROLLER`, `SEQUENCER*`,
//! and the `AllIcons` those screens' buttons use). Same rules as `gui_textures`: pixels of Create's own sheets, imported from
//! the player's jar at staging (`tools/gui_assets.py`), never committed; a missing sheet makes the screens draw flat.

use super::gui_textures::{gui, icon, Gui};

/// The sheets this file names (the staging step copies them; `tools/test_gui_assets.py` checks the list).
pub const SCREEN_SHEETS: [&str; 5] = ["filters", "filters_2", "player_inventory", "curiosities_2", "sequencer"];

pub const PLAYER_INVENTORY: Gui = gui("player_inventory", 0, 0, 176, 108);
pub const FILTER: Gui = gui("filters", 0, 0, 214, 99);
pub const ATTRIBUTE_FILTER: Gui = gui("filters", 0, 99, 241, 85);
pub const PACKAGE_FILTER: Gui = gui("filters_2", 0, 0, 218, 79);
pub const LINKED_CONTROLLER: Gui = gui("curiosities_2", 0, 0, 179, 109);

pub const SEQUENCER: Gui = gui("sequencer", 0, 0, 173, 161);
pub const SEQUENCER_INSTRUCTION: Gui = gui("sequencer", 0, 16, 162, 22);
pub const SEQUENCER_DELAY: Gui = gui("sequencer", 0, 60, 162, 22);
pub const SEQUENCER_END: Gui = gui("sequencer", 0, 82, 162, 22);
pub const SEQUENCER_EMPTY: Gui = gui("sequencer", 0, 104, 162, 22);
pub const SEQUENCER_AWAIT: Gui = gui("sequencer", 0, 162, 162, 22);

/// `AllIcons` of the buttons (`newRow()` / `next()` from `I_ADD`, column then row).
pub const I_ADD: Gui = icon(0, 0);
pub const I_TRASH: Gui = icon(1, 0);
pub const I_BLACKLIST: Gui = icon(8, 0);
pub const I_WHITELIST: Gui = icon(9, 0);
pub const I_WHITELIST_OR: Gui = icon(10, 0);
pub const I_WHITELIST_AND: Gui = icon(11, 0);
pub const I_WHITELIST_NOT: Gui = icon(12, 0);
pub const I_RESPECT_NBT: Gui = icon(13, 0);
pub const I_IGNORE_NBT: Gui = icon(14, 0);
pub const I_ADD_INVERTED_ATTRIBUTE: Gui = icon(7, 4);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_sit_where_all_icons_puts_them() {
        assert_eq!((I_TRASH.u, I_TRASH.v), (16, 0));
        assert_eq!((I_WHITELIST_NOT.u, I_WHITELIST_NOT.v), (192, 0));
        assert_eq!((I_IGNORE_NBT.u, I_IGNORE_NBT.v), (224, 0));
        assert_eq!((I_ADD_INVERTED_ATTRIBUTE.u, I_ADD_INVERTED_ATTRIBUTE.v), (112, 64));
    }

    #[test]
    fn the_attribute_filter_is_the_lower_part_of_the_filter_sheet() {
        assert_eq!(FILTER.sheet, ATTRIBUTE_FILTER.sheet);
        assert_eq!(ATTRIBUTE_FILTER.v, FILTER.h);
    }

    #[test]
    fn every_sheet_named_here_is_listed() {
        for piece in [PLAYER_INVENTORY, FILTER, ATTRIBUTE_FILTER, PACKAGE_FILTER, LINKED_CONTROLLER, SEQUENCER, SEQUENCER_EMPTY] {
            assert!(SCREEN_SHEETS.contains(&piece.sheet), "{}", piece.sheet);
        }
    }
}
