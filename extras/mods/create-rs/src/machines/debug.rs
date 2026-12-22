//! `/createdebug`: what the mod can't write to the game's log (a mod's `eprintln!` never reaches `latest.log`), shown in
//! chat for play-testing: the compatibility gaps hit so far and the particle path's counters. `/createdebug particles`
//! also sends twenty flames at the player through the same call the machines use.

use crate::compat::{Flow, Hooks, Host, NativeCommand, ParticleOptions, ParticleType, PerformCommandEvent, RegisterCommandsEvent};

struct Debug;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Debug)
}

impl Hooks for Debug {
    fn register_commands(&self, _: &mut dyn Host, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.push(NativeCommand::new("createdebug"));
        event.commands.push(NativeCommand::new("createdebug <text:text>"));
    }

    fn perform_command(&self, host: &mut dyn Host, event: &mut PerformCommandEvent<'_>) -> Flow {
        let line = event.command.trim();
        let Some(rest) = (if line == "createdebug" { Some("") } else { line.strip_prefix("createdebug ") }) else {
            return Flow::Continue;
        };
        let uuid = event.player.uuid;
        // `/createdebug be X Y Z`: a mod block entity's slots and data as the server holds them (`data get block`
        // shows the data only).
        if let Some(args) = rest.trim().strip_prefix("be ") {
            let pos: Vec<i32> = args.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            let line = match pos.as_slice() {
                [x, y, z] => match host.mod_block_entity([*x, *y, *z]) {
                    Some(entity) => {
                        let items: Vec<String> = entity
                            .items
                            .iter()
                            .enumerate()
                            .map(|(i, s)| match s {
                                Some(s) => format!("{i}:{}x{}", s.item, s.count),
                                None => format!("{i}:-"),
                            })
                            .collect();
                        // The saved data is what `data get block` shows (its debug form here is unreadable bytes).
                        format!("{} slots [{}] data slots {:?}", entity.id, items.join(" "), entity.data)
                    }
                    None => "no mod block entity there".to_owned(),
                },
                _ => "usage: /createdebug be X Y Z".to_owned(),
            };
            super::train_net::tell(host, uuid, line);
            return Flow::Cancel;
        }
        if rest.trim() == "particles" {
            let p = event.player.position;
            let sent = host.send_particles(
                &ParticleOptions::simple(ParticleType::Flame),
                None,
                [p[0], p[1] + 1.0, p[2] + 2.0],
                [0.3, 0.3, 0.3],
                0.01,
                20,
            );
            super::train_net::tell(host, uuid, format!("send_particles flame x20: {sent}"));
        }
        super::train_net::tell(host, uuid, crate::compat::fx_stats::report());
        let gaps = crate::compat::gaps_seen();
        super::train_net::tell(host, uuid, format!("gaps ({}): {}", gaps.len(), gaps.join(", ")));
        Flow::Cancel
    }
}
