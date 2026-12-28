//! The players' money, which another plugin keeps, and the payments under way.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit::price::{OPEN, Payment, Unpaid};
use soulkit::uuid;
use soulkit_server::Texts;
use soulkit_server::sdk::services::Economy;
use soulkit_server::sdk::{Concurrent, Load, OfflinePlayer, Owner, Result, Uuid, error, scheduler};
use soulplots_commands::pay::{self, Bank};
use soulplots_commands::{Changer, Server};
use soulplots_core::money::{Before, take};

use crate::around::Around;
use crate::plugin::SoulPlots;

/// How long the number of a payment stays in the file of the plots that no start decides about, in
/// milliseconds. The list of payments keeps those of an economy that is away.
const KEPT_MS: i64 = 31 * 24 * 60 * 60 * 1000;

/// See the module. Empty until [`Self::open`].
#[derive(Debug, Default)]
pub struct Till(OnceLock<soulkit_server::Till>);

impl Till {
    /// Opens the list of payments in the plugin's folder. Belongs into `load`.
    pub fn open(&self, texts: &Arc<Texts>, folder: &Path) {
        match take(folder) {
            Ok(open) if open.is_empty() => {}
            Ok(open) => texts.send(Sender::Console, open.iter().map(left_open).collect()),
            Err(e) => {
                error!("the payments of an older version cannot be read, so nobody can pay: {e}");
                return;
            }
        }
        self.0
            .get_or_init(|| soulkit_server::Till::open("soulplots", texts, folder));
    }

    /// Hears from the plugin with the money what it has saved, so that finished payments go from the
    /// list at once. Belongs into `load`, after [`Self::open`].
    pub fn load(&self, load: &mut Load<SoulPlots, Concurrent>) -> Result<()> {
        self.0.get().map_or(Ok(()), |till| till.load(load))
    }

    /// Itself, if there is a plugin that keeps the money.
    pub fn bank(&self) -> Option<&dyn Bank> {
        (self.0.get().is_some() && Economy::available()).then_some(self)
    }

    /// Settles what was under way when the server stopped. Belongs into `enable`, after the plots
    /// are read.
    pub fn enable(&self, server: &Arc<Around>) -> Result<()> {
        if let Some(till) = self.0.get() {
            till.enable();
        }
        let server = Arc::clone(server);
        // The plugin with the money may start after this one.
        scheduler::run_on(Owner::Global, 2, move |_| {
            scheduler::run_async(move || server.till.decide(&server))?;
            Ok(())
        })?;
        Ok(())
    }

    /// Decides about each payment that was open when the server stopped: what it was for has taken
    /// place if its number stands with the plots. Only off the tick.
    pub fn decide(&self, server: &Around) {
        let files = server.areas.files();
        let Some(till) = self.0.get().filter(|_| files.is_read()) else {
            return;
        };
        let view = files.plots();
        for (number, _) in till.pending() {
            if view.paid().contains(&number) {
                pay::over(server, number);
            } else if let Err(why) = till.back(number) {
                error!(
                    "payment {number} does not go back, which the next start tries again: {why:?}"
                );
            }
        }
        let is_old = |number: &u64| {
            i64::try_from(*number).is_ok_and(|begun| begun < server.now_ms() - KEPT_MS)
        };
        let old: Vec<_> = view.paid().iter().copied().filter(is_old).collect();
        if !old.is_empty() {
            // If this fails, the next start tries again.
            let _ = server.change(&Changer::Own, &mut |view| {
                for number in &old {
                    view.forget_payment(*number);
                }
                Ok(())
            });
        }
    }

    fn get(&self) -> std::result::Result<&soulkit_server::Till, Unpaid> {
        self.0.get().ok_or(Unpaid::NotNoted)
    }
}

impl Bank for Till {
    fn balance(&self, player: u128) -> Option<f64> {
        Economy::balance(Uuid::from_u128(player), "").ok()
    }

    fn shown(&self, amount: f64) -> String {
        Economy::format("", amount).unwrap_or_else(|_| amount.to_string())
    }

    fn pay(&self, payment: Payment) -> std::result::Result<u64, Unpaid> {
        self.get()?.pay(payment)
    }

    fn begin(&self, payment: Payment) -> std::result::Result<u64, Unpaid> {
        self.get()?.begin(payment)
    }

    fn done(&self, number: u64) -> std::result::Result<(), Unpaid> {
        self.get()?.done(number)
    }

    fn back(&self, number: u64) -> std::result::Result<(), Unpaid> {
        self.get()?.back(number)
    }
}

/// Nobody can say whether that money had moved.
fn left_open(payment: &Before) -> Message {
    let [from, to] = payment.players().map(|player| {
        let Some(player) = player else {
            return Message::new("pay.nobody");
        };
        let name = OfflinePlayer::of(Uuid::from_u128(player)).name();
        let name = name.ok().flatten().filter(|name| !name.is_empty());
        Message::text(name.unwrap_or_else(|| uuid::write(player)))
    });
    let plot = payment.plot.as_deref().unwrap_or("?");
    Message::new("pay.left-open")
        .arg(payment.amount.to_string())
        .arg(from)
        .arg(to)
        .arg(payment.command.clone())
        .arg(format!("{};{plot}", payment.area))
        .arg(OPEN)
}
