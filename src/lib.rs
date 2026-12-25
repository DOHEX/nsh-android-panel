#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

use std::sync::Arc;

use nsh_core::prelude::*;

pub mod android;
mod fake;
mod panel;
mod seam;
mod types;

pub use android::{AndroidPanelHost, android_host};
pub use fake::{FAKE_NAME, FakePanelHost};
pub use panel::Panel;
pub use seam::{PanelHost, backend, set_backend};
pub use types::{
    BarAppearance, NSH_PANEL_KEY, OpenMainAppOptions, PanelContext, PanelError, PanelOptions,
    PanelSource, SoftInputMode,
};

#[native_module("nsh-android-panel")]
fn native(registry: &mut Registry) {
    #[cfg(target_os = "android")]
    {
        if seam::backend().is_none() {
            seam::set_backend(Some(android_host()));
        }
    }

    registry
        .module::<Panel>()
        .fake(FAKE_NAME, Arc::new(FakePanelHost::default()))
        .reexport(
            &[],
            &[
                "PanelContext",
                "PanelSource",
                "PanelOptions",
                "OpenMainAppOptions",
                "BarAppearance",
                "SoftInputMode",
                "PanelError",
            ],
        );
}
