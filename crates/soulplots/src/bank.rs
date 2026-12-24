//! The players' money, which another plugin keeps, and the file every payment is noted in first.

use std::io;
use std::path::Path;

use soulkit::message::Message;
use soulkit::uuid;
use soulkit_server::sdk::services::{Economy, Outcome, Refusal};
use soulkit_server::sdk::{OfflinePlayer, Result, Uuid, error};
use soulplots_commands::{Bank, Unpaid};
use soulplots_core::money::{FILE, Ledger, OPEN, Open, Payment};

/// The one currency SoulPlots knows: what the plugin with the money takes by default.
const CURRENCY: &str = "";

/// See the module.
#[derive(Debug)]
pub struct Till {
    /// `None` if the file cannot be opened: then nobody pays.
    ledger: Option<Ledger>,
    /// What was under way when the server crashed.
    open: Vec<Open>,
}

impl Till {
    /// Opens the file in the plugin's folder.
    pub fn open(folder: &Path) -> Self {
        let (ledger, open) = match Ledger::load(folder) {
            Ok((ledger, open)) => (Some(ledger), open),
            Err(e) => {
                error!("{FILE} cannot be opened, so nobody can pay for plots: {e}");
                (None, Vec::new())
            }
        };
        Self { ledger, open }
    }

    /// For the console: what was under way when the server crashed.
    pub fn left_open(&self) -> Vec<Message> {
        self.open.iter().map(left_open).collect()
    }

    /// Itself, if there is a plugin that keeps the money.
    pub fn bank(&self) -> Option<&dyn Bank> {
        Economy::available().then_some(self)
    }

    fn ledger(&self) -> io::Result<&Ledger> {
        let ledger = self.ledger.as_ref();
        ledger.ok_or_else(|| io::Error::other("the file cannot be opened"))
    }
}

impl Bank for Till {
    fn balance(&self, player: u128) -> Option<f64> {
        Economy::balance(Uuid::from_u128(player), CURRENCY).ok()
    }

    fn pay(
        &self,
        from: Option<u128>,
        to: Option<u128>,
        amount: f64,
    ) -> std::result::Result<(), Unpaid> {
        let [from, to] = [from, to].map(|player| player.map(Uuid::from_u128));
        if let Some(to) = to
            && !Economy::has_account(to).unwrap_or(true)
        {
            // If this fails, so does the payment.
            let _ = Economy::create_account(to);
        }
        let outcome = match (from, to) {
            (Some(from), Some(to)) => Economy::transfer(from, to, CURRENCY, amount),
            (Some(from), None) => Economy::withdraw(from, CURRENCY, amount),
            (None, Some(to)) => Economy::deposit(to, CURRENCY, amount),
            (None, None) => return Ok(()),
        };
        done(outcome)
    }

    fn shown(&self, amount: f64) -> String {
        Economy::format(CURRENCY, amount).unwrap_or_else(|_| amount.to_string())
    }

    fn begin(&self, payment: &Payment) -> io::Result<u64> {
        self.ledger()?.begin(payment).inspect_err(|e| {
            error!("a payment cannot be written to {FILE}, so it does not take place: {e}");
        })
    }

    fn end(&self, number: u64) {
        let ended = self.ledger().and_then(|ledger| ledger.end(number));
        if let Err(e) = ended {
            error!("the end of a payment cannot be written to {FILE}: {e}");
        }
    }
}

fn done(outcome: Result<Outcome>) -> std::result::Result<(), Unpaid> {
    let outcome = outcome.map_err(|_| Unpaid::Failed)?;
    match outcome.refused {
        None => Ok(()),
        Some(Refusal::InsufficientFunds) => Err(Unpaid::Poor),
        Some(_) => Err(Unpaid::Failed),
    }
}

/// Nobody can say whether that money had moved.
fn left_open(open: &Open) -> Message {
    let payment = &open.payment;
    let name = |player: Option<u128>| {
        let Some(player) = player else {
            return Message::new("pay.nobody");
        };
        let name = OfflinePlayer::of(Uuid::from_u128(player)).name();
        let name = name.ok().flatten().filter(|name| !name.is_empty());
        Message::text(name.unwrap_or_else(|| uuid::write(player)))
    };
    let plot = payment.plot.as_deref().unwrap_or("?");
    Message::new("pay.left-open")
        .arg(payment.amount.to_string())
        .arg(name(payment.from))
        .arg(name(payment.to))
        .arg(payment.command.clone())
        .arg(format!("{};{plot}", payment.area))
        .arg(OPEN)
}
