//! The single values of a plot as other plugins see them, and their versions.

use std::collections::BTreeMap;
use std::sync::Arc;

use soulkit_api::Value as _;
use soulkit_server::api::version;
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::Data;
use soulplots_api::{Home, Part, Version, Versions, Who};
use soulplots_core::flag::ForeignFlags;
use soulplots_core::outside;
use soulplots_core::plot::{AnyFlag, Plot, Role};
use soulplots_core::view::View;

use soulplots_commands::access::Spot;

/// A value of a plot that has a version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Field {
    Owners,
    Trusted,
    Added,
    Denied,
    Alias,
    Home,
    /// All flags together that players see.
    Flags,
    /// The flag with this name, of whichever plugin.
    Flag(Arc<str>),
}

/// What every plot has.
pub static PARTS: [(&str, Field, Part); 7] = [
    ("owners", Field::Owners, Part::Owners),
    ("trusted", Field::Trusted, Part::Members),
    ("added", Field::Added, Part::Members),
    ("denied", Field::Denied, Part::Members),
    ("alias", Field::Alias, Part::Rest),
    ("home", Field::Home, Part::Rest),
    ("flags", Field::Flags, Part::Flags),
];

/// A plot at one moment, or that there is none, and the flags other plugins have described.
#[derive(Clone, Copy, Debug)]
pub struct Values<'a> {
    pub plot: Option<&'a Plot>,
    pub foreign: &'a ForeignFlags,
}

impl<'a> Values<'a> {
    /// Those of the plot that has this id.
    pub fn at(view: &'a View, spot: Spot, foreign: &'a ForeignFlags) -> Self {
        let plot = view.area(spot.area).and_then(|area| {
            let number = area.plots.at(spot.id)?;
            area.plots.get(number)
        });
        Self { plot, foreign }
    }

    /// `None` if the plot or the value is not there.
    pub fn get(&self, field: &Field) -> Option<Data> {
        let plot = self.plot?;
        Some(match field {
            Field::Owners => owners(plot).into_data(),
            Field::Trusted => people(plot, Role::Trusted).into_data(),
            Field::Added => people(plot, Role::Added).into_data(),
            Field::Denied => people(plot, Role::Denied).into_data(),
            Field::Alias => plot.alias()?.to_owned().into_data(),
            Field::Home => home(plot)?.into_data(),
            Field::Flags => self.flags().into_data(),
            Field::Flag(name) => self.flag(plot, name)?.into_data(),
        })
    }

    pub fn version(&self, field: &Field) -> Version {
        version(self.get(field).as_ref())
    }

    /// The versions of these parts, and of each flag if `flags` is one of them.
    pub fn versions(&self, wants: impl Fn(Part) -> bool) -> Versions {
        let mut versions = Versions::new();
        for (name, field, part) in &PARTS {
            if !wants(part.clone()) {
                continue;
            }
            let all = self.get(field);
            versions.insert((*name).to_owned(), version(all.as_ref()));
            if let (Field::Flags, Some(Data::Fields(all))) = (field, all) {
                let each = all.iter();
                let each = each.map(|(one, value)| (format!("flags.{one}"), version(Some(value))));
                versions.extend(each);
            }
        }
        versions
    }

    /// The flags players see, each with its value as they type it.
    pub fn flags(&self) -> BTreeMap<String, String> {
        let flags = self.plot.map(|plot| outside::flags(plot, self.foreign));
        flags.into_iter().flatten().collect()
    }

    /// The text of any flag. One that nobody has described, because its plugin is not there yet, is told
    /// as it is kept, which is the same.
    fn flag(&self, plot: &Plot, name: &str) -> Option<String> {
        let kept = || plot.more()?.foreign_text(name);
        match AnyFlag::find(name, self.foreign) {
            Some(AnyFlag::Own(flag)) => Some(plot.flags.get(flag)?.to_string()),
            Some(AnyFlag::Foreign(flag)) => Some(flag.shown(kept()?)?.into_owned()),
            None => kept().map(str::to_owned),
        }
    }

    /// Whether there is a flag with this name: somebody has described it, or the plot has a value of it.
    pub fn knows(&self, name: &str) -> bool {
        let is_kept = |plot: &Plot| plot.foreign().iter().any(|one| one.is(name));
        AnyFlag::find(name, self.foreign).is_some() || self.plot.is_some_and(is_kept)
    }
}

pub fn owners(plot: &Plot) -> Vec<Uuid> {
    plot.owners().map(Uuid::from_u128).collect()
}

pub fn people(plot: &Plot, role: Role) -> Vec<Who> {
    let everybody = plot.members.everybody() == Some(role);
    let everybody = everybody.then_some(Who::Everybody).into_iter();
    let named = plot.members.list(role).map(Uuid::from_u128);
    everybody.chain(named.map(Who::Player)).collect()
}

pub fn home(plot: &Plot) -> Option<Home> {
    let home = plot.home()?;
    let [x, y, z] = home.at;
    Some(Home {
        x,
        y,
        z,
        yaw: home.yaw.into(),
        pitch: home.pitch.into(),
    })
}
