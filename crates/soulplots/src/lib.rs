//! The SoulPlots plugin: connects commands, rules and ground to a Soulshale server.

#![deny(unsafe_code)]

mod generator;
mod nodes;
mod plugin;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulPlots);
