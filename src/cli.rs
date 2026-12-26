// SPDX-License-Identifier: MPL-2.0

//! Handles the CLI arguments passed to Moto.

use clap::Parser;

#[derive(Parser)]
pub struct Args {
    #[arg(short, long, default_value = "moto:newtab")]
    /// The starting URL to open Moto with.
    pub url: String,
}
