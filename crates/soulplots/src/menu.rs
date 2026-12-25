//! Menus whose items type a command for the player who clicks them.

use std::sync::{Arc, Mutex, PoisonError};

use soulkit::message::Message;
use soulkit_server::sdk::abi::events::menu_flag;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, Owner, scheduler};
use soulplots_commands::Button;

use crate::plugin::SoulPlots;
use crate::travel::Travel;

/// Buttons in a row, and rows at most.
const ROW: u32 = 9;
const ROWS: u32 = 6;
/// The menus of chests, in front of the number of their rows.
const TYPE: &str = "minecraft:generic_9x";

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
    let count = u32::try_from(buttons.len()).unwrap_or(u32::MAX);
    let rows = count.div_ceil(ROW).clamp(1, ROWS);
    let mut menu = Menu::chest(rows, texts.text(title, Some(uuid)));
    let mut lines = Vec::new();
    let finished = |text: &Message| travel.languages.finished(texts, text, uuid);
    for (button, slot) in buttons.into_iter().zip(0..rows * ROW) {
        let name = finished(&button.name);
        let lore = button.lore.iter().map(finished);
        let about = ItemMeta::new().lore(lore);
        let item = ItemStack::of(&button.item, 1)?
            .with_name(&name)?
            .with(&about)?;
        menu = menu.set(slot, item);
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
            if let Some(locked) = ours(plugin, event.player(), event.flags(), event.menu_type()) {
                locked.guard_drag(event);
            }
            Ok(())
        })?;
    load.on::<event::InventoryClick>()
        .handle(|plugin, _, event| {
            let player = event.player();
            let Some(locked) = ours(plugin, player, event.flags(), event.menu_type()) else {
                return Ok(());
            };
            locked.guard_click(event);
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
            if ours(plugin, player, event.flags(), event.menu_type()).is_some()
                && let Some(online) = plugin.rights.kept.players.get(player.to_u128())
            {
                online.own.menu.set(Vec::new());
            }
            Ok(())
        })?;
    Ok(())
}

/// The slots of one of our menus, all locked: nobody takes the items or puts others there. `None`
/// for a menu of somebody else.
fn ours(plugin: &SoulPlots, player: Uuid, flags: u32, menu_type: &str) -> Option<LockedSlots> {
    if flags & menu_flag::PLUGIN == 0 {
        return None;
    }
    let rows: u32 = menu_type.strip_prefix(TYPE)?.parse().ok()?;
    let online = plugin.rights.kept.players.get(player.to_u128())?;
    let is_open = online.own.menu.is_open();
    is_open.then(|| LockedSlots::top(rows * ROW))
}
