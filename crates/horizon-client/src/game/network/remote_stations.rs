//! A server's workstation menus on this client: the server opens the menu
//! (`ClientboundOpenScreenPacket` with the station's `MenuType`), the
//! station screen draws it, and its clicks and buttons are predicted on the
//! menu engine (`Game::menu_session`) and sent, as
//! `MultiPlayerGameMode.handleContainerInput` and `handleInventoryButtonClick`
//! do. The menu's client-side `slotsChanged` follows the server's slots, and
//! its data slots come in `ClientboundContainerSetDataPacket`.
use super::{
    Game, Screen,
    stations::{Kind, Station},
};
use horizon_protocol::packets::play::{self, Serverbound as S};

impl Game<'_> {
    /// The server opened workstation menu `menu` in window `container`.
    pub(super) fn remote_open_station(
        &mut self,
        container: i32,
        menu: String,
        kind: Kind,
        title: horizon_client::text::Text,
        pos: [i32; 3],
    ) {
        if let Some(r) = self.remote.as_mut() {
            r.menu.set(Some((container, menu)));
            r.menu_state_id = 0;
            r.set_menu_title(Some(title));
        }
        self.mount_menu_reset();
        self.book = None;
        self.mod_screen = None;
        self.craft_size = 2;
        self.container = None;
        self.station = Some(Station::new_kind(kind, pos));
        self.set_screen(Screen::Inventory);
        self.capture(false);
    }

    /// Window `container` is the server's workstation menu, open here.
    pub(super) fn remote_station_open(&self, container: i32) -> bool {
        self.station.is_some()
            && self
                .remote
                .as_ref()
                .and_then(|r| r.menu.as_ref())
                .is_some_and(|(id, name)| {
                    *id == container && Self::remote_station_kind(name).is_some()
                })
    }

    /// The server set station slot `internal`: the client menu's
    /// `Slot.set` runs its container's `setChanged`, so the loom lists the
    /// patterns its inputs allow, the stonecutter the recipes of its input and
    /// the merchant the offer its payment buys, which a result take uses up
    /// (`MerchantContainer.updateSellItem`).
    pub(super) fn remote_station_slot_changed(&mut self, internal: usize) {
        if !self.station.as_ref().is_some_and(|s| {
            matches!(
                s.kind,
                Kind::Loom
                    | Kind::Stonecutter
                    | Kind::Grindstone
                    | Kind::Anvil
                    | Kind::Smithing
                    | Kind::Cartography
                    | Kind::Merchant
            )
        }) {
            return;
        }
        // The loom recomputes its selectable patterns on every input change
        // (`LoomMenu.slotsChanged`): keep what the menu session derived so a
        // push from the server fills the pattern buttons, not just a local click.
        let mut loom = None;
        let loom_open = self.station.as_ref().is_some_and(|s| s.kind == Kind::Loom);
        self.menu_session(|menu, env, to_menu| {
            let i = to_menu(internal)?;
            let stack = menu.slot(i).cloned();
            menu.set_slot(env, i, stack);
            if loom_open {
                loom = Some((menu.data[0], menu.loom_patterns.clone()));
            }
            Some(true)
        });
        if let Some((selected, patterns)) = loom {
            if let Some(s) = self.station.as_mut() {
                s.loom.selected = usize::try_from(selected).ok();
                s.loom.patterns = patterns;
            }
            self.loom_screen_changed();
        }
        if internal == super::stations::INPUT
            && self
                .station
                .as_ref()
                .is_some_and(|s| s.kind == Kind::Stonecutter)
        {
            // The client menu's `Slot.set` on the input runs the screen's
            // listener (`StonecutterMenu.container.setChanged`), which
            // `setupRecipeList` fills from the new input: a server's push
            // must list the recipes itself, not just rewind the scroller.
            let input = self
                .station
                .as_ref()
                .and_then(|s| s.inputs.first().and_then(Clone::clone));
            let stone = stone_setup_recipes(&self.stations().recipes.stonecutting, input.as_ref());
            if let Some(s) = self.station.as_mut() {
                s.stone = stone;
                s.stonecutter_changed();
            }
        }
        // AnvilScreen.slotChanged: the box shows the new input's name, which
        // its responder sends.
        self.remote_anvil_rename();
    }

    /// `AbstractContainerMenu.setData` from the server.
    pub(super) fn remote_station_data(&mut self, id: usize, value: i16) {
        let Some(s) = self.station.as_mut() else {
            return;
        };
        match (s.kind, id) {
            // LoomMenu.selectedBannerPatternIndex.
            (Kind::Loom, 0) => s.loom.selected = usize::try_from(value).ok(),
            // StonecutterMenu.selectedRecipeIndex.
            (Kind::Stonecutter, 0) => s.selected = usize::try_from(value).ok(),
            (Kind::Smithing, 0) => s.smithing_error = value != 0,
            // AnvilMenu.cost. A cost outside this short is corrected by
            // `remote_anvil_wide_cost`, which arrives after this packet.
            (Kind::Anvil, 0) => s.anvil.cost = i32::from(value),
            // EnchantmentMenu: costs, the seed (the screen's glyph names),
            // the clues' enchantments and levels.
            (Kind::Enchanting, 0..3) => s.offers.costs[id] = i32::from(value),
            (Kind::Enchanting, 3) => self.level.xp_seed = i32::from(value),
            (Kind::Enchanting, 4..7) => {
                let name = self.remote.as_ref().and_then(|r| {
                    r.registries
                        .name("minecraft:enchantment", i32::from(value))
                        .map(std::sync::Arc::<str>::from)
                });
                let level = s.offers.clues[id - 4].as_ref().map_or(1, |(_, l)| *l);
                s.offers.clues[id - 4] = name.map(|n| (n, level));
            }
            (Kind::Enchanting, 7..10) => {
                if let Some((_, level)) = s.offers.clues[id - 7].as_mut() {
                    *level = value.max(0) as u32;
                }
            }
            // BeaconMenu: the levels, then the powers (BeaconScreen's
            // dataChanged shows the menu's).
            (Kind::Beacon, 0) => s.beacon_levels = Some(i32::from(value)),
            (Kind::Beacon, 1 | 2) => {
                let effect = self.remote_effect_id(i32::from(value) - 1);
                let index =
                    effect.and_then(|e| super::beacon::EFFECTS.iter().position(|(n, _)| *n == e));
                if let Some(s) = self.station.as_mut() {
                    s.beacon[id - 1] = index;
                }
            }
            _ => {}
        }
    }

    /// `horizon:anvil_cost`, after the anvil's `ContainerSetData` short: the
    /// signed level cost when that short cannot hold it.
    pub(super) fn remote_anvil_wide_cost(&mut self, data: &[u8]) {
        let Ok(cost) = horizon_protocol::anvil_cost::decode(data) else {
            log::debug!("Horizon: a bad anvil cost payload");
            return;
        };
        if !self.remote_station_open(cost.window) {
            return;
        }
        if let Some(s) = self.station.as_mut()
            && s.kind == Kind::Anvil
        {
            s.anvil.cost = cost.cost;
        }
    }

    /// `AnvilScreen.onNameChanged` on a server: the rename box's text (blank
    /// when it is the input's own name) goes to the server when the menu's
    /// `setItemName` takes it.
    pub(super) fn remote_anvil_rename(&mut self) {
        if self.remote.is_none() {
            return;
        }
        let Some(s) = self
            .station
            .as_ref()
            .filter(|s| s.kind == Kind::Anvil && s.inputs[0].is_some())
        else {
            return;
        };
        let name = self.anvil_item_name(s);
        if s.anvil_sent.as_deref() == Some(&name) {
            return;
        }
        if let Some(s) = self.station.as_mut() {
            s.anvil_sent = Some(name.clone());
        }
        self.send(S::RenameItem(play::RenameItem { name }));
    }

    /// `MultiPlayerGameMode.handleInventoryButtonClick`: the screen already
    /// ran `clickMenuButton` on its own menu.
    pub(super) fn remote_station_button(&self, button: i32) {
        if let Some((container, _)) = self.remote.as_ref().and_then(|r| r.menu.as_ref())
            && self.remote_station_open(*container)
        {
            let _ = self.remote_button_click(button);
        }
    }
}

/// `StonecutterMenu.setupRecipeList`: the indices into `stonecutting` whose
/// input the stack matches, in registry order, with none selected; the input
/// item is kept as the list's own, as `Stonecutter.input` records it.
fn stone_setup_recipes(
    stonecutting: &[horizon_client::stations::Stonecutting],
    input: Option<&horizon_client::items::ItemStack>,
) -> horizon_client::menu::Stonecutter {
    let mut stone = horizon_client::menu::Stonecutter::default();
    let Some(stack) = input else {
        return stone;
    };
    stone.input = Some(stack.item.clone());
    stone.recipes = stonecutting
        .iter()
        .enumerate()
        .filter(|(_, r)| r.input.test(stack))
        .map(|(i, _)| i)
        .collect();
    stone
}

#[cfg(test)]
mod tests {
    use horizon_client::items::ItemStack;
    use horizon_client::stations::Stonecutting;
    use std::sync::Arc;

    fn recipe(id: &str, input: &str, result: &str) -> Stonecutting {
        Stonecutting {
            id: id.into(),
            input: horizon_client::crafting::Ingredient::of(vec![input.to_owned()]),
            result: stack(result, 1),
        }
    }

    fn stack(item: &str, count: u32) -> ItemStack {
        ItemStack {
            item: Arc::from(item),
            count,
            damage: 0,
            extra: None,
        }
    }

    #[test]
    fn stonecutter_lists_the_recipes_of_the_pushed_input() {
        let recipes = vec![
            recipe(
                "minecraft:stone_stairs",
                "minecraft:stone",
                "minecraft:stone_stairs",
            ),
            recipe(
                "minecraft:stone_bricks",
                "minecraft:stone",
                "minecraft:stone_bricks",
            ),
            recipe(
                "minecraft:oak_planks",
                "minecraft:oak_log",
                "minecraft:oak_planks",
            ),
        ];
        // A stone input lists only the two stone recipes, in registry order.
        let stone = super::stone_setup_recipes(&recipes, Some(&stack("minecraft:stone", 1)));
        assert_eq!(stone.recipes, vec![0, 1]);
        assert_eq!(stone.input.as_deref(), Some("minecraft:stone"));
        // Oak log lists its one recipe.
        let log = super::stone_setup_recipes(&recipes, Some(&stack("minecraft:oak_log", 1)));
        assert_eq!(log.recipes, vec![2]);
        // Nothing in the input clears the list and the remembered item.
        let empty = super::stone_setup_recipes(&recipes, None);
        assert!(empty.recipes.is_empty());
        assert_eq!(empty.input, None);
        // An item no recipe takes lists nothing.
        let junk = super::stone_setup_recipes(&recipes, Some(&stack("minecraft:dirt", 1)));
        assert!(junk.recipes.is_empty());
    }
}
