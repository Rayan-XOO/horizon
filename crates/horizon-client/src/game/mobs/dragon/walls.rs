use super::*;
use horizon_core::random::RandomSource;

impl Game<'_> {
    /// `EnderDragon.checkWalls` over the head, neck and body, one box at a
    /// time. A block that is neither air nor `#dragon_transparent` breaks
    /// when griefing is allowed (`canEntityGrief` for the dragon), its parts
    /// let the dragon destroy it (unanswered: not `#dragon_immune`), no mod
    /// keeps it (`LivingDestroyBlockEvent`) and it is not `#dragon_immune`,
    /// which a yes does not bypass; any other puts the dragon in a wall. A
    /// box that breaks a block sends level event 2008 at a random block of
    /// the box.
    pub(super) fn dragon_check_walls(&mut self) {
        let mut in_wall = false;
        let Some(d) = self.dragon.as_ref() else {
            return;
        };
        let griefing = self.can_entity_grief(Some(d.id));
        let boxes = [d.part_box(0), d.part_box(1), d.part_box(2)];
        let dragon_id = d.id;
        let tags = &self.items().block_tags;
        let transparent = tags
            .get("minecraft:dragon_transparent")
            .cloned()
            .unwrap_or_default();
        let immune = tags
            .get("minecraft:dragon_immune")
            .cloned()
            .unwrap_or_default();
        let air = self.world.air;
        for b in boxes {
            let (lo, hi) = (b.min_position(), b.max_position());
            let (x0, y0, z0) = (
                lo.x.floor() as i32,
                lo.y.floor() as i32,
                lo.z.floor() as i32,
            );
            let (x1, y1, z1) = (
                hi.x.floor() as i32,
                hi.y.floor() as i32,
                hi.z.floor() as i32,
            );
            let mut removed = Vec::new();
            for x in x0..=x1 {
                for y in y0..=y1 {
                    for z in z0..=z1 {
                        let state = self.world.block(x, y, z);
                        let name = &self.res.facts().get(state).name;
                        if self.res.facts().is_air(state) || transparent.contains(&**name) {
                            continue;
                        }
                        // Griefing, then what the block's parts answer.
                        let is_immune = immune.contains(&**name);
                        if griefing && self.entity_may_destroy(dragon_id, [x, y, z], !is_immune) {
                            removed.push(([x, y, z], is_immune));
                        } else {
                            in_wall = true;
                        }
                    }
                }
            }
            // LivingDestroyBlockEvent: a block a mod keeps is still in the wall.
            if !mod_api::__private::mods().is_empty() {
                removed.retain(|&(p, _)| {
                    let kept = !self.may_destroy(dragon_id, "minecraft:ender_dragon", p);
                    in_wall |= kept;
                    !kept
                });
            }
            // #dragon_immune still holds after both: such a block stays, in the wall.
            removed.retain(|&(_, is_immune)| {
                in_wall |= is_immune;
                !is_immune
            });
            let broke = !removed.is_empty();
            for (p, _) in removed {
                let _ = self.level_set(p, air);
            }
            if broke {
                // `levelEvent(2008, randomPos, 0)`: a random block of this
                // box, the dragon's random drawing x, then y, then z. The
                // event draws the puff here and sends it to the guests.
                let [rx, ry, rz] = {
                    let d = self.dragon.as_mut().unwrap();
                    [
                        d.random.next_int_bound(x1 - x0 + 1).unwrap_or(0),
                        d.random.next_int_bound(y1 - y0 + 1).unwrap_or(0),
                        d.random.next_int_bound(z1 - z0 + 1).unwrap_or(0),
                    ]
                };
                self.level_event_at(2008, [x0 + rx, y0 + ry, z0 + rz], 0);
            }
        }
        if let Some(d) = self.dragon.as_mut() {
            d.in_wall = in_wall;
        }
    }
}
