//! What a plot does to a player besides the effects of SoulKit.

use std::sync::{Arc, Mutex, PoisonError};

use soulkit_server::sdk::abi::game_mode;
use soulkit_server::sdk::abi::players::sound_source;
use soulkit_server::sdk::view::Border;
use soulkit_server::sdk::{Ctx, Player, Result, Uuid, debug};
use soulplots_core::visit::Stay;

/// Makes music as loud everywhere on a plot, however large it is.
const VOLUME: f32 = 64.0;

/// What a player has from the place they are at, and gives back when they leave it.
#[derive(Debug, Default)]
pub struct Felt(Mutex<Now>);

#[derive(Debug, Default)]
struct Now {
    /// Whether they could fly in survival or adventure mode before; `None`: the place has no say.
    flew: Option<bool>,
    music: Option<Arc<str>>,
    border: Option<i32>,
}

impl Felt {
    /// Applies what is not so yet, and takes the rest back. What the player has is asked, as every
    /// new game mode changes it.
    pub fn follow(&self, ctx: &Ctx<'_>, player: u128, stay: &Stay) {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let uuid = Uuid::from_u128(player);
        let all = [
            fly(ctx, uuid, &mut now.flew, stay.flies),
            play(uuid, &mut now.music, stay.music.as_ref()),
            end_world(uuid, &mut now.border, stay.border),
        ];
        for failed in all.into_iter().filter_map(Result::err) {
            // The player is gone.
            debug!("something of a place does not hold: {failed}");
        }
    }

    /// The game has stopped the music, as in every new world.
    pub fn forget_music(&self) {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        now.music = None;
    }
}

fn fly(ctx: &Ctx<'_>, uuid: Uuid, flew: &mut Option<bool>, wanted: Option<bool>) -> Result<()> {
    if wanted.is_none() && flew.is_none() {
        return Ok(());
    }
    let player = ctx.player(uuid);
    let mode = u32::try_from(player.game_mode()?).unwrap_or(game_mode::SURVIVAL);
    if mode == game_mode::SPECTATOR {
        // They fly anyway, and get their next game mode with what belongs to it.
        *flew = wanted.and(*flew);
        return Ok(());
    }
    let by_mode = mode == game_mode::CREATIVE;
    let may = player.may_fly()?;
    let target = if let Some(wanted) = wanted {
        flew.get_or_insert(may && !by_mode);
        wanted
    } else {
        by_mode || flew.take() == Some(true)
    };
    if may != target {
        player.set_may_fly(target)?;
    }
    Ok(())
}

fn play(uuid: Uuid, now: &mut Option<Arc<str>>, disc: Option<&Arc<str>>) -> Result<()> {
    if now.as_ref() == disc {
        return Ok(());
    }
    let player = Player::new(uuid);
    let before = std::mem::replace(now, disc.cloned());
    if let Some(sound) = before.as_deref().and_then(sound) {
        player.stop_sound(&sound, sound_source::RECORD)?;
    }
    if let Some(sound) = disc.map(AsRef::as_ref).and_then(sound) {
        let at = player.position()?.pos;
        player.sound(&sound, sound_source::RECORD, at, VOLUME, 1.0)?;
    }
    Ok(())
}

/// The sound of a disc; `None` if the item is none.
fn sound(item: &str) -> Option<String> {
    let disc = item.strip_prefix("music_disc_")?;
    Some(format!("minecraft:music_disc.{disc}"))
}

fn end_world(uuid: Uuid, now: &mut Option<i32>, wanted: Option<i32>) -> Result<()> {
    if *now == wanted {
        return Ok(());
    }
    *now = wanted;
    let border = wanted.map(|far| Border::new(0.0, 0.0, 2.0 * f64::from(far)));
    Player::new(uuid).view().border(border.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_discs_have_a_sound() {
        let cat = sound("music_disc_cat");
        assert_eq!(cat.as_deref(), Some("minecraft:music_disc.cat"));
        assert_eq!(sound("stone"), None);
    }
}
