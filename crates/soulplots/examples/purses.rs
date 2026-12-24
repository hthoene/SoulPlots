//! A plugin that keeps money, for `scripts/server.py test`: everybody begins with $1000, until the
//! server stops. SoulPlots cannot do this itself, as a WASM plugin is never called while it runs.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::services::{
    EconomyProvider, Outcome, Refusal, ServicePriority, register_economy,
};
use soulkit_server::sdk::{Concurrent, ConcurrentPlugin, export_plugin};

/// What everybody has at first.
const FIRST: f64 = 1000.0;

/// The plugin.
struct Keeper;

impl ConcurrentPlugin for Keeper {
    fn load(_: &mut Load<Self, Concurrent>) -> Result<Self> {
        register_economy(ServicePriority::Normal, Purses::default())?;
        Ok(Self)
    }
}

/// The money of each player who had any payment.
#[derive(Default)]
struct Purses(Mutex<HashMap<u128, f64>>);

impl Purses {
    fn all(&self) -> MutexGuard<'_, HashMap<u128, f64>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, account: Uuid, by: f64) -> Outcome {
        let mut all = self.all();
        let purse = all.entry(account.to_u128()).or_insert(FIRST);
        if *purse + by < 0.0 {
            return Outcome::refused(Refusal::InsufficientFunds, Some(*purse));
        }
        *purse += by;
        Outcome::done(*purse)
    }
}

impl EconomyProvider for Purses {
    fn name(&self) -> String {
        "Trial".to_owned()
    }

    fn currency_name(&self, _: &str, _: bool) -> String {
        "$".to_owned()
    }

    fn format(&self, _: &str, amount: f64) -> String {
        format!("${amount}")
    }

    fn has_account(&self, _: Uuid) -> bool {
        true
    }

    fn create_account(&self, _: Uuid) -> Result<()> {
        Ok(())
    }

    fn balance(&self, account: Uuid, _: &str) -> Result<f64> {
        let purse = self.all().get(&account.to_u128()).copied();
        Ok(purse.unwrap_or(FIRST))
    }

    fn deposit(&self, account: Uuid, _: &str, amount: f64) -> Result<Outcome> {
        Ok(self.change(account, amount))
    }

    fn withdraw(&self, account: Uuid, _: &str, amount: f64) -> Result<Outcome> {
        Ok(self.change(account, -amount))
    }
}

export_plugin!(concurrent Keeper);
