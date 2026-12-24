//! The SoulPlots plugin: connects commands, rules and ground to a Soulshale server.

#![deny(unsafe_code)]

mod areas;
mod around;
mod bank;
mod borders;
mod expiry;
mod files;
mod generator;
mod handler;
mod menu;
mod needs;
mod nodes;
mod plugin;
mod protects;
mod rights;
mod roads;
mod said;
mod travel;
mod trial;
mod visit;
mod works;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulPlots);
