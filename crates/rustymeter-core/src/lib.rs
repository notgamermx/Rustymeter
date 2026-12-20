//! Rustymeter core engine: configuration parser, measures, meters, Lua runtime, skins,
//! `.rmskin` installer, and Windows desktop host.

pub mod app;
pub mod command_handler;
pub mod config_parser;
pub mod if_actions;
pub mod lua_script;
pub mod manage_ui;
pub mod measures;
pub mod meters;
pub mod skin;
pub mod skin_installer;
pub mod skin_registry;
pub mod wallpaper;

pub use config_parser::{BuiltinVars, ConfigParser};
pub use skin::Skin;
pub use skin_registry::SkinRegistry;
