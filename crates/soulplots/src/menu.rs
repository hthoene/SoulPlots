//! Menus whose items type a command for the player who clicks them.

use std::sync::{Arc, Mutex, PoisonError};

use soulkit::message::Message;
use soulkit_server::sdk::abi::events::menu_flag;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, Owner, scheduler};
use soulplots_commands::Button;

use crate::plugin::SoulPlots;
use crate::travel::Travel;

/// One row: nine buttons.
const ROWS: u32 = 1;
const SLOTS: u32 = ROWS * 9;
const TYPE: &str = "minecraft:generic_9x1";
/// Nobody takes the items or puts others there.
const LOCKED: LockedSlots = LockedSlots::top(SLOTS);

/// The lines behind the slots of the menu a player has open; none without one.
#[derive(Debug, Default)]
pub struct Shown(Mutex<Vec<String>>);

impl Shown {
    fn set(&self, lines: Vec<String>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = lines;
    }

    fn line(&self, slot: i32) -> Option<String> {
        let slot = usize::try_from(slot).ok()?;
        let lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        lines.get(slot).cloned()
    }

    fn is_open(&self) -> bool {
        let lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        !lines.is_empty()
    }
}

/// Opens a menu in the next tick of the player's world: commands may run in another one.
pub fn open(travel: &Travel, player: u128, title: &Message, buttons: Vec<Button>) -> Result<()> {
    let uuid = Uuid::from_u128(player);
    let texts = &travel.texts;
    let mut menu = Menu::chest(ROWS, texts.text(title, Some(uuid)));
    let mut lines = Vec::new();
    for (button, slot) in buttons.into_iter().zip(0..SLOTS) {
        let name = texts.text(&button.name, Some(uuid));
        menu = menu.set(slot, ItemStack::of(&button.item, 1)?.with_name(&name)?);
        lines.push(button.line);
    }
    let kept = Arc::clone(&travel.kept);
    scheduler::run_on(Owner::Entity(uuid), 0, move |ctx| {
        ctx.player(uuid).open(&menu)?;
        // Only now, as opening it closes the one before.
        if let Some(online) = kept.players.get(player) {
            online.own.menu.set(lines);
        }
        Ok(())
    })?;
    Ok(())
}

/// Has clicks count. Belongs into `load`.
pub fn follow(load: &mut Load<SoulPlots, Concurrent>) -> Result<()> {
    load.on::<event::InventoryDrag>()
        .handle(|plugin, _, event| {
            if is_ours(plugin, event.player(), event.flags(), event.menu_type()) {
                LOCKED.guard_drag(event);
            }
            Ok(())
        })?;
    load.on::<event::InventoryClick>()
        .handle(|plugin, _, event| {
            let player = event.player();
            if !is_ours(plugin, player, event.flags(), event.menu_type()) {
                return Ok(());
            }
            LOCKED.guard_click(event);
            let online = plugin.rights.kept.players.get(player.to_u128());
            let line = online.and_then(|online| online.own.menu.line(event.slot()));
            let Some(line) = line else {
                return Ok(());
            };
            // The menu cannot close while the click is judged.
            let kit = Arc::clone(&plugin.kit);
            scheduler::run_on(Owner::Entity(player), 0, move |ctx| {
                ctx.player(player).close_menu()?;
                kit.run(&line, player.to_u128(), ctx)
            })?;
            Ok(())
        })?;
    load.on::<event::InventoryClose>()
        .handle(|plugin, _, event| {
            let player = event.player();
            if is_ours(plugin, player, event.flags(), event.menu_type())
                && let Some(online) = plugin.rights.kept.players.get(player.to_u128())
            {
                online.own.menu.set(Vec::new());
            }
            Ok(())
        })?;
    Ok(())
}

fn is_ours(plugin: &SoulPlots, player: Uuid, flags: u32, menu_type: &str) -> bool {
    let is_like_ours = flags & menu_flag::PLUGIN != 0 && menu_type == TYPE;
    let online = is_like_ours.then(|| plugin.rights.kept.players.get(player.to_u128()));
    online
        .flatten()
        .is_some_and(|online| online.own.menu.is_open())
}
