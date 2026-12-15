//! lp-devices: the panels Libre Panel drives (docs/RUST.md, R6): their catalog, as
//! devices/models.py has it (what the theme format checks a theme's display against, R3), and
//! their drivers: the Hongtai family's and the MAJESTY's (hongtai), which comes in Rust
//! alone, on its serial port (serial); the TURZX USB panels (turzx: their video, with its
//! bit rate (rate), and their single pictures), found on the bus (usb) and driven through
//! Libre Panel's engine (engine); PNG files (png); and lp-panel, to try a panel with.

// The catalog and what the renderer stands on: wherever Libre Panel draws, a browser too
// (rust/web, the website's live panel).
pub mod base;
pub mod engine;
pub mod models;
pub mod png;
/// What a run with the highest rights holds back (lp-rights, which was this crate's rights.rs).
pub use lp_rights as rights;
pub mod scene;
mod table;

// The drivers and what they reach a panel through: where there are panels to drive.
macro_rules! where_panels_are {
    ($($module:item)*) => {
        $(
            #[cfg(not(target_family = "wasm"))]
            $module
        )*
    };
}

where_panels_are! {
    pub mod aigo;
    pub mod beada;
    pub mod changes;
    pub mod driver;
    pub mod h264;
    pub mod hongtai;
    pub mod jonsbo_ds916;
    pub mod jonsbo_zc360;
    pub mod keep;
    pub mod lianli;
    pub mod lianli_ring;
    pub mod link;
    pub mod ms9132;
    pub mod nzxt;
    pub mod ports;
    pub mod rate;
    pub mod serial;
    pub mod serial_panel;
    mod testbus;
    pub mod thermalright;
    pub mod thermaltake;
    pub mod turing_rev_c;
    pub mod turzx;
    pub mod turzx_direct;
    pub mod turzx_packet;
    pub mod udisp;
    pub mod usb;
    pub mod usb_link;
    pub mod valkyrie;
    pub mod waveshare;
}
#[cfg(windows)]
pub mod win_hid;
