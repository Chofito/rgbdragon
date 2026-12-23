//! Luces para el Redragon UCAL K673 PRO que siguen la música.
//! `engine` es la entrada de la interfaz gráfica. El resto se comparte con la CLI.
pub mod audio;
pub mod backup;
pub mod console;
pub mod control;
pub mod cover;
pub mod device;
pub mod engine;
pub mod keys;
pub mod lighting;
pub mod live;
pub mod profile;
pub mod protocol;
pub mod show;
pub mod spectrum;
#[cfg(windows)]
pub mod transport;
#[cfg(windows)]
pub mod typing;
#[cfg(windows)]
pub mod windows;
