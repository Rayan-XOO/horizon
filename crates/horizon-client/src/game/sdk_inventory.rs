use crate::game::{Game, Screen};
use horizon_client::{creative::Creative, items::ItemStack, text::Text};
use horizon_mod_sdk::{game::StatusEffect, inventory::*};

const MAX_TOOLTIP_LINES: usize = 128;

impl Game<'_> {
    /// `net::block_id`: the block at one loaded position, named from its
    /// state. `None` outside the loaded chunks and the distant terrain, or
    /// with no player behind the client.
    pub(in crate::game) fn sdk_block(&self, x: i32, y: i32, z: i32) -> Option<horizon_mod_sdk::net::Block> {
        self.player.as_ref()?;
        if !self.world.chunks.contains_key(&(x >> 4, z >> 4)) {
            return None;
        }
        let state = self.world.block(x, y, z);
        let id = self.res.facts().get(state).name.to_string();
        Some(horizon_mod_sdk::net::Block {
            id,
            state: state.0,
        })
    }

    /// `world::biome`: the registry id of the biome at one loaded position
    /// (`BiomeManager.getNoiseBiomeAtPosition`'s quart cell, as the client
    /// draws it). `None` outside the loaded chunks and the distant terrain,
    /// or with no player behind the client.
    pub(in crate::game) fn sdk_biome(&self, x: i32, y: i32, z: i32) -> Option<String> {
        self.player.as_ref()?;
        let chunk = self.world.chunks.get(&(x >> 4, z >> 4))?;
        Some(world_biomes!(self).name(chunk.biome(x, y, z)).to_owned())
    }

    pub(super) fn sdk_inventory(&mut self, query: &[u8]) -> Vec<u8> {
        match postcard::from_bytes::<Query>(query) {
            Ok(Query::Inventory) => postcard::to_allocvec(&self.sdk_inventory_view()),
            Ok(Query::Menu) => postcard::to_allocvec(&self.sdk_menu_view()),
            Ok(Query::Tooltip(slot)) => postcard::to_allocvec(&self.sdk_slot_tooltip(slot)),
            Ok(Query::Components(slot)) => postcard::to_allocvec(&self.sdk_slot_components(slot)),
            Ok(Query::StyledTooltip(slot)) => {
                return postcard::to_allocvec(&self.sdk_styled_tooltip(slot))
                    .ok()
                    .filter(|reply| reply.len() <= 256 * 1024)
                    .unwrap_or_default();
            }
            Err(_) => return Vec::new(),
        }
        .unwrap_or_default()
    }

    fn sdk_item(&self, stack: &ItemStack) -> Stack {
        let enchantments = |list: &[(std::sync::Arc<str>, u32)]| {
            list.iter()
                .map(|(id, level)| (id.to_string(), *level))
                .collect()
        };
        Stack {
            id: stack.item.to_string(),
            count: stack.count,
            damage: stack.damage,
            max_damage: self.items().stack_max_damage(stack),
            enchantments: enchantments(stack.enchantments()),
            stored_enchantments: enchantments(stack.stored_enchantments()),
        }
    }

    fn sdk_inventory_view(&self) -> Option<Inventory> {
        self.player.as_ref()?;
        let stack = |item: &Option<ItemStack>| item.as_ref().map(|s| self.sdk_item(s));
        Some(Inventory {
            slots: self.inventory.iter().take(36).map(stack).collect(),
            armor: self.armor.each_ref().map(stack),
            offhand: stack(&self.offhand),
            selected_hotbar: self.selected as u8,
        })
    }

    fn sdk_menu_slot_ids(&self) -> Option<Vec<usize>> {
        (self.player.is_some() && matches!(self.screen, Screen::Inventory | Screen::Creative))
            .then(|| self.slots())
    }

    fn sdk_menu_stack(&mut self, id: usize) -> Option<ItemStack> {
        if self.creative_tab_open() && id >= Creative::DISPLAY {
            let first = self.creative_screen.first_row(&self.pack.names);
            return self
                .creative_screen
                .items(&self.pack.names)
                .get(first * 9 + id - Creative::DISPLAY)
                .filter(|stack| stack.count > 0)
                .cloned();
        }
        self.slot_view(id)
    }

    fn sdk_menu_view(&mut self) -> Option<Menu> {
        let ids = self.sdk_menu_slot_ids()?;
        let slots = ids
            .into_iter()
            .take(1024)
            .map(|id| {
                let stack = self.sdk_menu_stack(id);
                (id as u32, stack.as_ref().map(|stack| self.sdk_item(stack)))
            })
            .collect();
        Some(Menu {
            kind: self
                .remote
                .as_ref()
                .and_then(|r| r.menu.as_ref())
                .map(|(_, kind)| kind.clone()),
            slots,
            carried: self.carried.as_ref().map(|s| self.sdk_item(s)),
        })
    }

    fn sdk_slot_stack(&mut self, slot: Slot) -> Option<ItemStack> {
        self.player.as_ref()?;
        match slot {
            Slot::Inventory(i) if i < 36 => self.inventory.get(i as usize).cloned().flatten(),
            Slot::Armor(i) => self.armor.get(i as usize).cloned().flatten(),
            Slot::Offhand => self.offhand.clone(),
            Slot::Menu(id) => {
                let id = id as usize;
                self.sdk_menu_slot_ids()
                    .filter(|ids| ids.contains(&id))
                    .and_then(|_| self.sdk_menu_stack(id))
            }
            Slot::Carried if matches!(self.screen, Screen::Inventory | Screen::Creative) => {
                self.carried.clone()
            }
            _ => None,
        }
    }

    fn sdk_slot_components(&mut self, slot: Slot) -> Option<String> {
        let stack = self.sdk_slot_stack(slot)?;
        let patch = horizon_client::item_data::encode_components_with_items(&stack, self.items())
            .map_or_else(|| "{}".into(), |tag| horizon_client::snbt::to_snbt(&tag));
        (patch.len() <= 256 * 1024).then_some(patch)
    }

    fn sdk_tooltip_lines(&mut self, slot: Slot) -> Vec<(Text, u32)> {
        let Some(stack) = self.sdk_slot_stack(slot) else {
            return Vec::new();
        };
        let creative = matches!(slot, Slot::Menu(id) if id as usize >= Creative::DISPLAY && self.creative_tab_open());
        self.stack_tooltip_lines(&stack, false, creative)
    }

    fn sdk_slot_tooltip(&mut self, slot: Slot) -> Vec<TooltipLine> {
        self.sdk_tooltip_lines(slot)
            .into_iter()
            .take(MAX_TOOLTIP_LINES)
            .map(|(text, color)| {
                let [r, g, b, a] = color.to_le_bytes();
                TooltipLine {
                    text: text.resolve_legacy().plain(),
                    argb: u32::from_be_bytes([a, r, g, b]),
                }
            })
            .collect()
    }

    fn sdk_styled_tooltip(&mut self, slot: Slot) -> Vec<Vec<TooltipSpan>> {
        self.sdk_tooltip_lines(slot)
            .into_iter()
            .take(MAX_TOOLTIP_LINES)
            .map(|(text, color)| {
                let [r, g, b, a] = color.to_le_bytes();
                let rgb = u32::from_be_bytes([0, r, g, b]);
                text.resolve_legacy()
                    .spans
                    .into_iter()
                    .map(|span| {
                        let style = span.style;
                        let text = match style.inline_object {
                            Some(ref object) if span.text == "\u{fffc}" => object.fallback().into(),
                            _ => span.text,
                        };
                        TooltipSpan {
                            text,
                            argb: (u32::from(a) << 24) | style.color.unwrap_or(rgb),
                            shadow_argb: style.shadow_color,
                            font: style.font,
                            bold: style.bold == Some(true),
                            italic: style.italic == Some(true),
                            underlined: style.underlined == Some(true),
                            strikethrough: style.strikethrough == Some(true),
                            obfuscated: style.obfuscated == Some(true),
                        }
                    })
                    .collect()
            })
            .collect()
    }

    pub(super) fn sdk_status_effects(&self) -> Vec<StatusEffect> {
        if self.player.is_none() {
            return Vec::new();
        }
        self.potions
            .effects
            .list
            .iter()
            .map(|effect| StatusEffect {
                id: horizon_client::crafting::qualified(effect.id),
                remaining_ticks: u32::try_from(effect.duration).ok(),
                amplifier: effect.amplifier.max(0) as u32,
                ambient: effect.ambient,
                show_particles: effect.visible,
                show_icon: effect.show_icon,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::chunk::Chunk;
    use std::sync::Arc;

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn styled_tooltip_keeps_the_colors_and_formatting_of_a_stack_name() {
        use horizon_client::command::snbt::parse_fully;

        let mut game = crate::game::native_machines::tests::server_game();
        game.player = Some(
            crate::game::PlayerMotion::new(
                game.motion,
                horizon_core::geometry::Vec3::new(0.0, 64.0, 0.0),
            )
            .unwrap(),
        );
        let mut book = ItemStack::new("minecraft:book", 1);
        book.data_mut().custom_name = Some(
            parse_fully(r##"{text:"A",color:"#123456",italic:false,extra:[{text:"§lB",color:"#654321",italic:true}]}"##)
                .unwrap(),
        );
        game.offhand = Some(book);

        let request = postcard::to_allocvec(&Query::StyledTooltip(Slot::Offhand)).unwrap();
        let lines: Vec<Vec<TooltipSpan>> =
            postcard::from_bytes(&game.sdk_inventory(&request)).unwrap();
        let [a, b] = lines[0].as_slice() else {
            panic!("expected two spans in the item name: {:?}", lines[0]);
        };
        assert_eq!(
            (a.text.as_str(), a.argb, a.italic, a.bold),
            ("A", 0xff123456, false, false)
        );
        assert_eq!(
            (b.text.as_str(), b.argb, b.italic, b.bold),
            ("B", 0xff654321, true, true)
        );

        let request = postcard::to_allocvec(&Query::Tooltip(Slot::Offhand)).unwrap();
        let lines: Vec<TooltipLine> = postcard::from_bytes(&game.sdk_inventory(&request)).unwrap();
        assert_eq!(lines[0].text, "AB");
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn component_lookup_reads_the_open_inventory_cursor() {
        use horizon_client::command::snbt::parse_fully;

        let mut game = crate::game::native_machines::tests::server_game();
        game.player = Some(
            crate::game::PlayerMotion::new(
                game.motion,
                horizon_core::geometry::Vec3::new(0.0, 64.0, 0.0),
            )
            .unwrap(),
        );
        let custom_data = parse_fully("{quest:7}").unwrap();
        let mut token = ItemStack::new("minecraft:paper", 1);
        token
            .data_mut()
            .set_other("minecraft:custom_data", Some(custom_data.clone()));
        game.carried = Some(token);

        let request = postcard::to_allocvec(&Query::Components(Slot::Carried)).unwrap();
        game.screen = Screen::Inventory;
        let patch = postcard::from_bytes::<Option<String>>(&game.sdk_inventory(&request))
            .unwrap()
            .unwrap();
        assert_eq!(
            parse_fully(&patch).unwrap().get("minecraft:custom_data"),
            Some(&custom_data)
        );

        game.screen = Screen::Playing;
        assert_eq!(
            postcard::from_bytes(&game.sdk_inventory(&request)),
            Ok(None::<String>)
        );
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_block_lookup_names_loaded_blocks_and_misses_the_rest() {
        let mut game = crate::game::native_machines::tests::server_game();
        game.build_registries();
        game.player = Some(
            crate::game::PlayerMotion::new(game.motion, horizon_core::geometry::Vec3::new(2.5, 71.0, 2.5))
                .unwrap(),
        );
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap()
            .0;
        let mut chunk = Chunk::empty(0, 0);
        chunk.set(2, 70, 5, stone);
        game.world.chunks.insert((0, 0), Arc::new(chunk));
        let block = game.sdk_block(2, 70, 5).expect("a loaded block");
        assert_eq!(block.id, "minecraft:stone");
        assert_eq!(block.state, stone);
        assert!(game.sdk_block(2, 71, 5).is_some_and(|b| b.id == "minecraft:air"));
        assert!(game.sdk_block(200, 70, 5).is_none());
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_biome_lookup_reads_the_loaded_chunk_biome() {
        let mut game = crate::game::native_machines::tests::server_game();
        game.build_registries();
        game.player = Some(
            crate::game::PlayerMotion::new(game.motion, horizon_core::geometry::Vec3::new(2.5, 71.0, 2.5))
                .unwrap(),
        );
        let badlands = world_biomes!(&game).id("minecraft:badlands");
        let mut chunk = Chunk::empty(0, 0);
        let qy = (70 - horizon_client::chunk::MIN_Y) >> 2;
        chunk.set_biome_cell(2 >> 2, qy, 5 >> 2, badlands);
        game.world.chunks.insert((0, 0), Arc::new(chunk.clone()));
        assert_eq!(game.sdk_biome(2, 70, 5).as_deref(), Some("minecraft:badlands"));
        assert!(game.sdk_biome(200, 70, 5).is_none(), "outside the loaded chunks");
        game.player = None;
        assert!(game.sdk_biome(2, 70, 5).is_none(), "no player behind the client");
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn weather_reads_the_level_rain_and_thunder() {
        let mut game = crate::game::native_machines::tests::server_game();
        game.build_registries();
        game.player = Some(
            crate::game::PlayerMotion::new(game.motion, horizon_core::geometry::Vec3::new(0.0, 64.0, 0.0))
                .unwrap(),
        );
        assert!(game.can_have_weather(), "the test world is an overworld");
        game.world.weather.raining = true;
        game.world.weather.thundering = true;
        game.world.weather.settle_levels();
        let w = game.sdk_weather().expect("a player in a world");
        assert!(w.raining && w.thundering);
        assert_eq!((w.rain, w.thunder), (1.0, 1.0));
        game.world.weather.raining = false;
        game.world.weather.thundering = false;
        game.world.weather.settle_levels();
        let w = game.sdk_weather().unwrap();
        assert!(!w.raining && !w.thundering);
        assert_eq!((w.rain, w.thunder), (0.0, 0.0));
        game.player = None;
        assert!(game.sdk_weather().is_none(), "no player behind the client");
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn server_info_reads_permission_difficulty_and_border() {
        let mut game = crate::game::native_machines::tests::server_game();
        game.build_registries();
        assert!(game.sdk_server_info().is_none(), "no player, no server info");
        game.player = Some(
            crate::game::PlayerMotion::new(game.motion, horizon_core::geometry::Vec3::new(0.0, 64.0, 0.0))
                .unwrap(),
        );
        game.ui.registries.permission = 3;
        game.ui.difficulty = 2;
        game.border.set_center([10.0, -20.0]);
        game.border.set_size(200.0);
        let info = game.sdk_server_info().expect("a player in a world");
        assert_eq!(info.permission, 3);
        assert_eq!(info.difficulty, 2);
        let border = info.border.expect("a loaded world has a border");
        assert_eq!(border.center, [10.0, -20.0]);
        assert_eq!(border.size, 200.0);
        assert_eq!(border.target_size, 200.0);
        assert_eq!(border.remaining_ticks, 0);
        assert_eq!(border.status, "stationary");
    }
}
