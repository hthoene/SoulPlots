//! Being done, ratings, and what plots cost.

use soulkit::config::{self, Id, List, Rule, Switch, Text, Whole};
use soulkit::message::Message;
use soulkit::settings;

use crate::money::{Price, Prices};

/// How many categories the menu asks one after the other, at most.
const MAX_CATEGORIES: usize = 20;

settings! {
    /// Plots their owner has marked with /plot done.
    pub struct Done {
        /// Whether only such plots can be rated.
        required_for_ratings: bool = false => Switch; mark(normal),
        /// Whether they count towards the number of plots a player can have.
        counts_towards_limit: bool = true => Switch; mark(careful),
        /// Whether nobody can build any more on them.
        restrict_building: bool = false => Switch; mark(careful),
        /// Whether players can download only such plots.
        required_for_download: bool = false => Switch; mark(normal),
    }
}

settings! {
    pub struct Claim {
        /// How many plots /plot auto 2,2 can claim at once, at most.
        max_auto_area: u32 = 4 => Whole(1, 1000); mark(careful) unit "plots",
    }
}

settings! {
    /// Plots that /plot area single makes of what a player has selected.
    pub struct SinglePlots {
        /// How many blocks one can have along each side. All ground in it is written into a file.
        max_size: u32 = 1000 => Whole(1, 10_000); mark(careful) unit "blocks",
    }
}

settings! {
    pub struct Comments {
        /// How many comments each of the three boxes of a plot holds. The oldest one of a full box goes
        /// when another comes.
        max_per_box: u32 = 100 => Whole(1, 1000); mark(normal),
    }
}

settings! {
    pub struct Ratings {
        /// Whether players say with /plot like and /plot dislike what they think of a plot, instead of
        /// giving points with /plot rate.
        use_likes: bool = false => Switch; mark(normal),
        /// What is rated, such as ["Idea", "Style"]: a menu asks for one after the other, each from 0 to
        /// 8 points. Without any, /plot rate takes a number from 1 to 10.
        categories: Vec<String> = Vec::new() => List(Text, MAX_CATEGORIES); mark(normal),
        /// The item in the menu for 0 points.
        block_0: String = wool("brown") => Id; mark(normal),
        /// The same for 1 point.
        block_1: String = wool("red") => Id; mark(normal),
        /// For 2 points.
        block_2: String = wool("orange") => Id; mark(normal),
        /// For 3 points.
        block_3: String = wool("yellow") => Id; mark(normal),
        /// For 4 points.
        block_4: String = wool("lime") => Id; mark(normal),
        /// For 5 points.
        block_5: String = wool("cyan") => Id; mark(normal),
        /// For 6 points.
        block_6: String = wool("blue") => Id; mark(normal),
        /// For 7 points.
        block_7: String = wool("purple") => Id; mark(normal),
        /// For 8 points.
        block_8: String = wool("magenta") => Id; mark(normal),
    }
}

fn wool(color: &str) -> String {
    format!("minecraft:{color}_wool")
}

impl Ratings {
    /// The items of the menu, from the fewest points to the most.
    pub fn blocks(&self) -> [&str; 9] {
        [
            &self.block_0,
            &self.block_1,
            &self.block_2,
            &self.block_3,
            &self.block_4,
            &self.block_5,
            &self.block_6,
            &self.block_7,
            &self.block_8,
        ]
    }
}

settings! {
    #[underscores]
    pub struct AreaEconomy {
        /// Whether plots cost something here. It also needs enabled-components.economy in config.toml.
        r#use: bool = false => Switch; mark(careful),
        prices: AreaPrices,
    }
}

settings! {
    /// Each one is a number, or a formula such as "100 * {plots}", where {plots} is the number of plots
    /// the player has.
    #[underscores]
    pub struct AreaPrices {
        /// What a plot costs.
        claim: Price = Price::fixed(100.0) => PriceRule; mark(careful),
        /// What joining costs, for each plot that is joined.
        merge: Price = Price::fixed(100.0) => PriceRule; mark(careful),
        /// What its owner gets for each plot given up.
        sell: Price = Price::fixed(100.0) => PriceRule; mark(careful),
    }
}

impl AreaEconomy {
    /// What holds in the area; `None` if nothing costs anything.
    pub fn prices(&self) -> Option<Prices> {
        self.r#use.then(|| Prices {
            claim: self.prices.claim.clone(),
            merge: self.prices.merge.clone(),
            sell: self.prices.sell.clone(),
        })
    }
}

/// The rule for a [`Price`].
struct PriceRule;

impl Rule for PriceRule {
    type Value = Price;

    fn read(&self, value: &config::Value<'_>) -> Result<Price, Message> {
        let number = value.as_decimal().filter(|number| *number >= 0.0);
        let formula = || Price::parse(value.as_str()?).ok();
        let price = number.map(Price::fixed).or_else(formula);
        price.ok_or_else(|| Message::new("setup.not-price"))
    }

    fn write(&self, price: &Price) -> String {
        price.number().map_or_else(
            || Text.write(&price.text().to_owned()),
            |number| number.to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::check_settings;

    use super::*;

    #[test]
    fn an_area_says_what_its_plots_cost() {
        check_settings::<AreaEconomy>();
        let text = "use = true\n[prices]\nclaim = \"100 * {plots}\"\nmerge = 7.5";
        let (economy, problems) = <AreaEconomy as config::Section>::parse("worlds.toml", text);
        assert!(problems.is_empty(), "{problems:?}");
        let prices = economy.prices().unwrap();
        assert_eq!(prices.claim.of(2), Ok(200.0));
        assert_eq!(
            (prices.merge.of(2), prices.sell.of(2)),
            (Ok(7.5), Ok(100.0))
        );
        assert_eq!(AreaEconomy::default().prices(), None);
        for wrong in ["claim = -1", "claim = \"ten\"", "claim = true"] {
            let text = format!("[prices]\n{wrong}");
            let (_, problems) = <AreaEconomy as config::Section>::parse("worlds.toml", &text);
            assert_eq!(problems.len(), 1, "{wrong}");
        }
    }
}
