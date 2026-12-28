//! Money: who pays what, and that it goes back if nothing comes of it.
//!
//! A command that costs something goes on off the tick, because each payment is written to the disk
//! before the money moves. One that costs nothing answers at once.
//!
//! Each payment has a number, which gets into the state of the plots with the change it is for
//! ([`Seen::paying`]). So after a crash the plots say whether that has taken place, and the payment is
//! kept, made or undone accordingly.

use std::sync::Arc;

use soulkit::command::Outcome;
use soulkit::command::caller::WithOwn;
use soulkit::command::run::Answer;
use soulkit::message::Message;
pub use soulkit::price::{Payment, Unpaid};
use soulplots_core::grid::PlotId;
use soulplots_core::money::{Price, Prices};
use soulplots_core::view::{Area, AreaNo};

use crate::seen::{Changer, Seen, Server};
use crate::{Asker, Effect, SoulPlots, access, look};

/// Pays nothing.
const FREE: &str = "soulplots.admin.economy.bypass";

/// The server's economy and the list of what is being paid. The plugin implements it, and tests
/// do. All but the first two write files, so only off the tick.
pub trait Bank: Send + Sync {
    /// What a player has; `None` if nobody knows.
    fn balance(&self, player: u128) -> Option<f64>;

    /// An amount for players, with its currency.
    fn shown(&self, amount: f64) -> String;

    /// Writes a payment down, moves the money and answers with the number of the payment. The number
    /// belongs into the same state of the plots as what the payment is for.
    fn pay(&self, payment: Payment) -> Result<u64, Unpaid>;

    /// Writes down money somebody will get once something has taken place.
    fn begin(&self, payment: Payment) -> Result<u64, Unpaid>;

    /// What a payment is for is on the disk. Whoever has not got their money yet gets it now.
    fn done(&self, number: u64) -> Result<(), Unpaid>;

    /// Nothing has come of what a payment is for: the money goes back.
    fn back(&self, number: u64) -> Result<(), Unpaid>;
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
        let (result, line) = paid(caller, &deal, change)?;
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
        let line = line.arg(bank.shown(deal.amount));
        return Err(line.arg(bank.shown(has)));
    }
    Ok(())
}

fn payment(caller: Asker<'_>, deal: &Deal) -> Payment {
    let area = caller.own().view.area(deal.area);
    let area = area.map_or("?", |area| &area.name);
    let plot = deal
        .plot
        .map_or_else(|| "?".to_owned(), |id| id.to_string());
    let what = format!("/plot {} {area};{plot}", deal.command);
    let mut payment = Payment::new(deal.amount, what);
    (payment.from, payment.to) = (deal.from, deal.to);
    payment
}

/// The sender, whose next change notes these payments.
fn paying<'a>(caller: Asker<'a>, numbers: &[u64]) -> WithOwn<'a, SoulPlots> {
    let own = Seen {
        paying: numbers.into(),
        ..caller.own().clone()
    };
    WithOwn { caller, own }
}

/// Pays, changes something for it, and answers with a line about the payment as well. Only off the
/// tick. If the change fails, the money goes back.
///
/// `change` makes one change of the plots, with the sender it is given.
pub fn paid<R>(
    caller: Asker<'_>,
    deal: &Deal,
    change: impl FnOnce(Asker<'_>) -> Result<R, Message>,
) -> Result<(R, Message), Message> {
    check(caller, deal)?;
    let server = &caller.own().server;
    let bank = server
        .bank()
        .ok_or_else(|| Message::new("pay.no-economy"))?;
    let number = bank
        .pay(payment(caller, deal))
        .map_err(|why| match check(caller, deal) {
            Err(line) if why == Unpaid::Poor => line,
            _ => refusal(why),
        })?;
    let amount = Message::from(bank.shown(deal.amount));
    match change(&paying(caller, &[number])) {
        Ok(result) => {
            let after = Arc::clone(server);
            server.saved(Box::new(move |_| {
                over(&*after, number);
            }));
            Ok((result, Message::new("pay.paid").arg(amount)))
        }
        Err(why) => {
            if bank.back(number).is_ok() {
                return Err(why);
            }
            let lost = Message::new("pay.not-back").arg(amount);
            Err(Message::join([why, Message::text(" "), lost]))
        }
    }
}

fn refusal(why: Unpaid) -> Message {
    Message::new(match why {
        Unpaid::NoEconomy => "pay.no-economy",
        Unpaid::NotNoted => "pay.not-noted",
        _ => "pay.failed",
    })
}

/// What a payment is for is on the disk, so it ends, and with it goes its number. Answers whether it
/// has; else the next start sees to it.
pub fn over(server: &dyn Server, number: u64) -> bool {
    let is_over = server.bank().is_some_and(|bank| bank.done(number).is_ok());
    if is_over {
        // If this fails, a number too many stands there.
        let _ = server.change(&Changer::Own, &mut |view| {
            view.forget_payment(number);
            Ok(())
        });
    }
    is_over
}

/// Changes something that brings players money, each their own amount. They get it as soon as the
/// change is on the disk, so that nobody has both after a crash.
///
/// `change` makes one change of the plots, with the sender it is given.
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
        let mut numbers: Vec<u64> = Vec::new();
        // No money has moved, so this only ends them.
        let undo = |numbers: &[u64]| {
            for number in numbers {
                let _ = bank.back(*number);
            }
        };
        for deal in &deals {
            match bank.begin(payment(caller, deal)) {
                Ok(number) => numbers.push(number),
                Err(why) => {
                    undo(&numbers);
                    return Err(refusal(why).into());
                }
            }
        }
        if let Err(why) = change(&paying(caller, &numbers)) {
            undo(&numbers);
            return Err(why.into());
        }
        let is_saved = server.save();
        let mut lines = Vec::new();
        for (&number, deal) in numbers.iter().zip(&deals) {
            let is_paid = is_saved && over(&**server, number);
            let line = match (is_paid, is_saved) {
                (true, _) => "pay.got",
                (false, true) => "pay.not-given",
                (false, false) => "pay.later",
            };
            let is_own = deal.to.is_some() && deal.to == crate::begin::who(caller);
            let line = Message::new(line).arg(bank.shown(deal.amount));
            match is_paid {
                true if is_own => lines.push(line),
                true => {}
                false => lines.push(look::error(line)),
            }
        }
        if !is_saved {
            let after = Arc::clone(server);
            server.saved(Box::new(move |_| {
                for number in numbers {
                    over(&*after, number);
                }
            }));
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
