//! Frame-local HUD primitives and item tooltip lines from prebuilt mods.
use super::MODS;
use crate::game::Game;
use horizon_client::{
    hud::{HudBatch, rgba},
    text::Text,
};
use horizon_mod_sdk::{hud, ui};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Overlays {
    layers: BTreeMap<hud::Layer, Vec<ui::Draw>>,
    tooltips: BTreeMap<String, Vec<hud::Line>>,
}

impl Overlays {
    pub(super) fn set(&mut self, layer: hud::Layer, mut draws: Vec<ui::Draw>) {
        draws.truncate(512);
        self.layers.insert(layer, draws);
    }

    pub(super) fn tooltip(&mut self, id: String, mut lines: Vec<hud::Line>) {
        if id.len() > 512 || (self.tooltips.len() >= 32 && !self.tooltips.contains_key(&id)) {
            return;
        }
        lines.truncate(horizon_mod_sdk::__host::HUD_LINES);
        self.tooltips.insert(id, lines);
    }

    pub(super) fn clear(&mut self) {
        self.layers.clear();
        self.tooltips.clear();
    }
}

impl Game<'_> {
    pub(in crate::game) fn sdk_draw_hud_layer(&self, name: &str, batch: &mut HudBatch) {
        let layer = match name {
            "minecraft:hotbar" => hud::Layer::Hotbar,
            "minecraft:player_health" => hud::Layer::PlayerHealth,
            "minecraft:effects" => hud::Layer::Effects,
            _ => return,
        };
        let draws: Vec<_> = MODS.with_borrow(|mods| {
            mods.iter()
                .filter(|m| m.started == Some(true) && self.native_on(&m.id))
                .filter_map(|m| m.overlays.layers.get(&layer))
                .flatten()
                .cloned()
                .collect()
        });
        self.sdk_draw(batch, &draws);
    }

    pub(in crate::game) fn sdk_append_tooltip(
        &self,
        item: &str,
        mut lines: Vec<(Text, u32)>,
    ) -> Vec<(Text, u32)> {
        MODS.with_borrow(|mods| {
            for extra in mods
                .iter()
                .filter(|m| m.started == Some(true) && self.native_on(&m.id))
                .filter_map(|m| m.overlays.tooltips.get(item))
                .flatten()
            {
                let [_, r, g, b] = extra.color.to_be_bytes();
                lines.push((Text::literal(&extra.text), rgba(r, g, b, 255)));
            }
        });
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize) -> hud::Line {
        hud::Line {
            text: n.to_string(),
            color: n as u32,
        }
    }

    #[test]
    fn overlays_keep_the_host_caps() {
        let mut overlays = Overlays::default();
        let draws = (0..600)
            .map(|i| {
                ui::Draw::Fill((
                    ui::Rect {
                        x: i as f32,
                        ..ui::Rect::default()
                    },
                    1,
                ))
            })
            .collect();
        overlays.set(hud::Layer::Hotbar, draws);
        assert_eq!(overlays.layers[&hud::Layer::Hotbar].len(), 512);
        overlays.set(
            hud::Layer::Hotbar,
            vec![ui::Draw::Fill((ui::Rect::default(), 2))],
        );
        assert_eq!(overlays.layers[&hud::Layer::Hotbar].len(), 1);

        for i in 0..31 {
            overlays.tooltip(format!("minecraft:item_{i}"), vec![line(i)]);
        }
        overlays.tooltip("minecraft:stone".into(), (0..40).map(line).collect());
        assert_eq!(overlays.tooltips.len(), 32);
        assert_eq!(
            overlays.tooltips["minecraft:stone"].len(),
            horizon_mod_sdk::__host::HUD_LINES
        );

        overlays.tooltip("minecraft:extra".into(), vec![line(99)]);
        assert_eq!(overlays.tooltips.len(), 32);
        overlays.tooltip("minecraft:item_0".into(), vec![line(50)]);
        assert_eq!(overlays.tooltips.len(), 32);
        assert_eq!(overlays.tooltips["minecraft:item_0"][0].text, "50");
        overlays.tooltip("x".repeat(513), vec![line(0)]);
        assert_eq!(overlays.tooltips.len(), 32);

        overlays.clear();
        assert!(overlays.layers.is_empty());
        assert!(overlays.tooltips.is_empty());
    }
}
