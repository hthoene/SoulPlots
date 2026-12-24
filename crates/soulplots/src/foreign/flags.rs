//! Flags of other plugins: they come at any time and stay until the server stops.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use soulkit_server::api::{Extensions, Gate, News};
use soulkit_server::sdk::{Concurrent, Load, Result, info, warn};
use soulplots_api::{FLAGS_VERSION, FlagKind, NewFlag, NewFlags};
use soulplots_core::flag::{Foreign, Kind, NoFlag};

use crate::areas::Areas;
use crate::plugin::SoulPlots;

/// Letters of a help.
const MAX_HELP: usize = 256;

/// Hears from now on which plugins add flags. Belongs into `load`.
pub(super) fn listen(
    load: &mut Load<SoulPlots, Concurrent>,
    areas: &Areas,
    gate: &Gate,
) -> Result<Extensions<NewFlags>> {
    let areas = areas.clone();
    // At the start plugins can be asked twice, and what is wrong with them is said once.
    let told: Mutex<BTreeMap<Arc<str>, Vec<String>>> = Mutex::default();
    let flags = Extensions::new("soulplots", FLAGS_VERSION, gate, move |_, news| {
        let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
        let (plugin, adds) = match news {
            News::Came { plugin, adds, .. } => (plugin, adds),
            // Its flags stay, and so do their values.
            News::Gone { plugin } => {
                told.remove(&plugin);
                return;
            }
        };
        let (flags, mut refused) = read(adds);
        let (new, more) = areas.describe(&plugin, flags);
        refused.extend(more);
        let lines = refused.into_iter();
        let lines =
            lines.map(|(name, why)| format!("{plugin} adds the flag {name} in vain: {why}"));
        let lines: Vec<_> = lines.collect();
        if told.get(&plugin) != Some(&lines) {
            for line in &lines {
                warn!("{line}");
            }
            told.insert(Arc::clone(&plugin), lines);
        }
        if !new.is_empty() {
            info!("{plugin} adds flags: {}", new.join(", "));
        }
    });
    flags.listen(load)?;
    Ok(flags)
}

/// The flags a plugin adds, and those of a kind nobody knows here.
pub(super) fn read(adds: NewFlags) -> (Vec<Foreign>, Vec<(Arc<str>, NoFlag)>) {
    let (mut flags, mut refused) = (Vec::new(), Vec::new());
    for flag in adds.flags {
        let NewFlag {
            name,
            kind,
            default,
            help,
            hidden,
        } = flag;
        let kind = match kind {
            FlagKind::Switch => Kind::Switch,
            FlagKind::Whole => Kind::Whole,
            FlagKind::Decimal => Kind::Decimal,
            FlagKind::Text => Kind::Text,
            FlagKind::Words => Kind::Words,
            FlagKind::Blocks => Kind::Blocks,
            _ => {
                refused.push((name.into(), NoFlag::Kind));
                continue;
            }
        };
        flags.push(Foreign {
            name: name.into(),
            kind,
            default: default.map(Into::into),
            help: line(&help).into(),
            is_hidden: hidden,
        });
    }
    (flags, refused)
}

/// One line players can read.
fn line(text: &str) -> String {
    let plain = |letter: char| if letter.is_control() { ' ' } else { letter };
    text.trim().chars().take(MAX_HELP).map(plain).collect()
}
