//! Whether changes are on the disk.

use soulkit_api::{Fault, Reason, Refused};
use soulplots_api::{Kept, MOST_SEEN, Seen, Stored, Version};
use soulplots_commands::access::Spot;
use soulplots_core::store::Written;
use soulplots_core::view::View;

use super::change::field;
use super::values::Values;
use super::{open_area, plot_id};

/// What has become of values with these versions, from the plots as they count and as the file has
/// them.
pub fn are_saved(now: &View, written: &Written, asked: &[Seen]) -> Result<Kept, Fault> {
    if asked.len() > MOST_SEEN {
        let text = format!("one call is about at most {MOST_SEEN} plots");
        let refused = Refused::new(Reason::Limit, text).with("limit", 1000_u32);
        return Err(refused.with("field", "plots".to_owned()).into());
    }
    let Written { view, problem } = written;
    let states = asked.iter().enumerate().map(|(index, seen)| {
        let place = u32::try_from(index).unwrap_or(u32::MAX);
        let at = |refused: Refused| refused.with("index", place);
        let (area, place) = open_area(now, &seen.area).map_err(at)?;
        let id = plot_id(place, &seen.plot).map_err(at)?;
        let spot = Spot { area, id };
        let mut versions = Vec::with_capacity(seen.versions.len());
        for (name, version) in &seen.versions {
            // Whoever asks right after a start may be faster than the plugin whose flag it is.
            let field = field(name);
            let field =
                field.map_err(|wrong| wrong.within("versions").at(index).within("plots"))?;
            versions.push((field, version));
        }
        let have = |view| {
            let values = Values::at(view, spot, now.foreign());
            let is_so = |(field, version): &(_, &Version)| values.version(field) == **version;
            versions.iter().all(is_so)
        };
        Ok(Stored::of(have(now), have(view), problem.is_some()))
    });
    let states = states.collect::<Result<_, Fault>>()?;
    let all = now.has_same_plots(view);
    let text = problem.as_ref().filter(|_| !all);
    Ok(Kept::new(all, text.map(|text| text.to_string()), states))
}
