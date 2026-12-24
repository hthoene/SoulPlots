//! What a plot does to a player besides the effects of SoulKit.

use std::sync::{Arc, Mutex, PoisonError};

use soulkit_server::sdk::abi::players::sound_source;
use soulkit_server::sdk::view::Border;
use soulkit_server::sdk::{Player, Result, Uuid, debug};
use soulplots_core::visit::Stay;

/// Makes music as loud everywhere on a plot, however large it is.
const VOLUME: f32 = 64.0;

/// What a player has from the place they are at, and gives back when they leave it.
#[derive(Debug, Default)]
pub struct Felt(Mutex<Now>);

#[derive(Debug, Default)]
struct Now {
    music: Option<Arc<str>>,
    border: Option<i32>,
}

impl Felt {
    /// Applies what is not so yet, and takes the rest back.
    pub fn follow(&self, player: u128, stay: &Stay) {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let uuid = Uuid::from_u128(player);
        let all = [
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
