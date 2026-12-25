#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

use nsh_core::prelude::*;

#[native_module("nsh-android-panel")]
fn native(_registry: &mut Registry) {}
