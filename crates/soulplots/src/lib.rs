//! The SoulPlots plugin: connects commands, rules and ground to a Soulshale server.

#![deny(unsafe_code)]

mod areas;
mod around;
mod bank;
mod borders;
mod changers;
mod contract;
mod expiry;
mod exports;
mod files;
mod followed;
mod foreign;
mod fresh;
mod generator;
mod handler;
mod library;
mod menu;
mod nature;
mod needs;
mod nodes;
mod plugin;
mod protects;
mod regions;
mod rights;
mod roads;
mod said;
mod travel;
mod untouched;
mod visit;
mod works;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulPlots);
