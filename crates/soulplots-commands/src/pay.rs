//! Money: who pays what, and that it goes back if nothing comes of it.
//!
//! A command that costs something goes on off the tick, because each payment is written to the disk
//! before the money moves. One that costs nothing answers at once.

use std::io;

use soulkit::command::Outcome;
use soulkit::command::run::Answer;
use soulkit::message::Message;
use soulplots_core::grid::PlotId;
use soulplots_core::money::{Payment, Price, Prices};
use soulplots_core::view::{Area, AreaNo, View};

use crate::{Asker, Effect, SoulPlots, access, look};

/// Pays nothing.
const FREE: &str = "soulplots.admin.economy.bypass";

/// The server's economy and the list of what is being paid. The plugin implements it, and tests
/// do.
pub trait Bank: Send + Sync {
    /// What a player has; `None` if nobody knows.
    fn balance(&self, player: u128) -> Option<f64>;

    /// Moves money. Without `from` or `to` the server pays or gets it.
    fn pay(&self, from: Option<u128>, to: Option<u128>, amount: f64) -> Result<(), Unpaid>;

    /// An amount for players, with its currency.
    fn shown(&self, amount: f64) -> String;

    /// Writes down that a payment is about to happen. Waits until it is on the disk, so only off
    /// the tick.
    fn begin(&self, payment: &Payment) -> io::Result<u64>;

    /// Payment and change are safe, or both undone.
    fn end(&self, number: u64);
}

/// Why no money moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpaid {
    /// Whoever pays has too little.
    Poor,
    /// The economy refuses for another reason.
    Failed,
}

/// Money for something at a plot.
#[derive(Clone, Copy, Debug)]
pub struct Deal {
    /// Who pays; `None` if the server does.
    pub from: Option<u128>,
    /// Who gets it; `None` if nobody does.
    pub to: Option<u128>,
    /// How much; 0 costs nothing and is not written down.
    pub amount: f64,
    /// What for.
    pub command: &'static str,
    /// Where.
    pub area: AreaNo,
    /// At which plot, if that is known before.
    pub plot: Option<PlotId>,
}

/// Whether plots cost money in an area, and somebody is there who takes it.
pub fn prices(caller: Asker<'_>, area: &Area) -> Option<std::sync::Arc<Prices>> {
    let is_on = caller.own().settings.enabled_components.economy;
    area.rules.prices.clone().filter(|_| is_on)
}

/// What several things cost a player who has so many plots; 0 if nothing costs anything, or not
/// them.
pub fn price(
    caller: Asker<'_>,
    area: &Area,
    which: impl FnOnce(&Prices) -> &Price,
    plots: usize,
    more: usize,
) -> Result<f64, Message> {
    let Some(prices) = prices(caller, area) else {
        return Ok(0.0);
    };
    if access::may(caller, FREE) {
        return Ok(0.0);
    }
    let price = which(&prices).of_more(plots, more);
    price.map_err(|_| Message::new("pay.no-price"))
}

/// What something with a price of its own costs a player; 0 where nothing costs anything.
pub fn fixed(caller: Asker<'_>, area: &Area, amount: f64) -> f64 {
    if prices(caller, area).is_none() || access::may(caller, FREE) {
        return 0.0;
    }
    amount
}

/// Changes something for money, and goes on with what came of it and a line about the payment. If
/// the change fails, the money goes back.
pub fn run<R: Send + 'static>(
    caller: Asker<'_>,
    deal: Deal,
    change: impl FnOnce(Asker<'_>) -> Result<R, Message> + Send + 'static,
    then: impl FnOnce(Asker<'_>, R, Vec<Message>) -> Answer<SoulPlots> + Send + 'static,
) -> Answer<SoulPlots> {
    if deal.amount <= 0.0 {
        let result = change(caller)?;
        return then(caller, result, Vec::new());
    }
    check(caller, &deal)?;
    Ok(Outcome::later(move |caller| {
        let (result, line) = paid(caller, &deal, || change(caller))?;
        then(caller, result, vec![line])
    }))
}

/// An error if something costs money and somebody has too little, or nobody takes it.
pub fn check(caller: Asker<'_>, deal: &Deal) -> Result<(), Message> {
    if deal.amount <= 0.0 {
        return Ok(());
    }
    let server = &caller.own().server;
    let bank = server
        .bank()
        .ok_or_else(|| Message::new("pay.no-economy"))?;
    let Some(player) = deal.from else {
        return Ok(());
    };
    let has = bank.balance(player).unwrap_or(0.0);
    if has < deal.amount {
        let line = Message::new("pay.too-poor");
        let line = line.arg(look::value(bank.shown(deal.amount)));
        return Err(line.arg(look::value(bank.shown(has))));
    }
    Ok(())
}

fn payment(caller: Asker<'_>, deal: &Deal) -> Payment {
    let seen = caller.own();
    let area = seen.view.area(deal.area);
    Payment {
        at_ms: seen.server.now_ms(),
        from: deal.from,
        to: deal.to,
        amount: deal.amount,
        command: deal.command.to_owned(),
        area: area.map_or_else(String::new, |area| area.name.to_string()),
        plot: deal.plot.map(|plot| plot.to_string()),
    }
}

/// Pays, changes something for it, and answers with a line about the payment as well. Only off the
/// tick. If the change fails, the money goes back.
pub fn paid<R>(
    caller: Asker<'_>,
    deal: &Deal,
    change: impl FnOnce() -> Result<R, Message>,
) -> Result<(R, Message), Message> {
    check(caller, deal)?;
    let server = &caller.own().server;
    let bank = server
        .bank()
        .ok_or_else(|| Message::new("pay.no-economy"))?;
    let number = bank.begin(&payment(caller, deal));
    let number = number.map_err(|_| Message::new("pay.not-noted"))?;
    if let Err(why) = bank.pay(deal.from, deal.to, deal.amount) {
        bank.end(number);
        return Err(match why {
            Unpaid::Poor => check(caller, deal)
                .err()
                .unwrap_or_else(|| Message::new("pay.failed")),
            Unpaid::Failed => Message::new("pay.failed"),
        });
    }
    let amount = look::value(bank.shown(deal.amount));
    match change() {
        Ok(result) => {
            end_when_saved(caller, number);
            Ok((result, Message::new("pay.paid").arg(amount)))
        }
        Err(why) => {
            if bank.pay(deal.to, deal.from, deal.amount).is_ok() {
                bank.end(number);
                return Err(why);
            }
            // The payment stays open, so the console names it at the next start.
            let lost = Message::new("pay.not-back").arg(amount);
            Err(Message::join([why, Message::text(" "), lost]))
        }
    }
}

/// The payment counts as done as soon as the change it was for is on the disk.
fn end_when_saved(caller: Asker<'_>, number: u64) {
    let server = std::sync::Arc::clone(&caller.own().server);
    let bank = std::sync::Arc::clone(&server);
    server.saved(Box::new(move |_: &std::sync::Arc<View>| {
        if let Some(bank) = bank.bank() {
            bank.end(number);
        }
    }));
}

/// Changes something that brings players money, each their own amount. What cannot be paid stays
/// open, and an admin finds it on the console at the next start.
pub fn reward(
    caller: Asker<'_>,
    deals: Vec<Deal>,
    change: impl FnOnce(Asker<'_>) -> Result<(), Message> + Send + 'static,
    then: impl FnOnce(Asker<'_>, Vec<Message>) -> Answer<SoulPlots> + Send + 'static,
) -> Answer<SoulPlots> {
    let deals: Vec<_> = deals.into_iter().filter(|deal| deal.amount > 0.0).collect();
    if deals.is_empty() {
        change(caller)?;
        return then(caller, Vec::new());
    }
    Ok(Outcome::later(move |caller: Asker<'_>| {
        let server = &caller.own().server;
        let bank = server
            .bank()
            .ok_or_else(|| Message::new("pay.no-economy"))?;
        let mut open: Vec<(u64, Deal)> = Vec::new();
        let undo = |open: &[(u64, Deal)]| {
            for (number, _) in open {
                bank.end(*number);
            }
        };
        for deal in deals {
            let number = bank.begin(&payment(caller, &deal));
            match number.map_err(|_| Message::new("pay.not-noted")) {
                Ok(number) => open.push((number, deal)),
                Err(why) => {
                    undo(&open);
                    return Err(why.into());
                }
            }
        }
        if let Err(why) = change(caller) {
            undo(&open);
            return Err(why.into());
        }
        let mut lines = Vec::new();
        for (number, deal) in open {
            let amount = look::value(bank.shown(deal.amount));
            let is_paid = bank.pay(deal.from, deal.to, deal.amount).is_ok();
            if is_paid {
                end_when_saved(caller, number);
            }
            let is_own = deal.to.is_some() && deal.to == crate::begin::who(caller);
            match (is_paid, is_own) {
                (true, true) => lines.push(Message::new("pay.got").arg(amount)),
                (true, false) => {}
                (false, _) => {
                    lines.push(look::error(Message::new("pay.not-given").arg(amount)));
                }
            }
        }
        then(caller, lines)
    }))
}

/// More lines behind those of an answer.
pub fn with(answer: Outcome<SoulPlots>, more: Vec<Message>) -> Outcome<SoulPlots> {
    match answer {
        Outcome::Reply(mut lines) => {
            lines.extend(more);
            Outcome::Reply(lines)
        }
        Outcome::Own(Effect::Travel { mut lines, trips }) => {
            lines.extend(more);
            Outcome::Own(Effect::Travel { lines, trips })
        }
        Outcome::Own(Effect::Tell { mut lines, others }) => {
            lines.extend(more);
            Outcome::Own(Effect::Tell { lines, others })
        }
        other => other,
    }
}
