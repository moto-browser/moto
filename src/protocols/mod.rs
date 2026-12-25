// SPDX-License-Identifier: MPL-2.0

use servo::protocol_handler::ProtocolRegistry;

use crate::protocols::{moto::MotoProtocolHandler, resource::ResourceProtocolHandler};

mod moto;
mod resource;

pub(crate) fn protocol_registry() -> ProtocolRegistry {
    let mut registry = ProtocolRegistry::default();
    let _ = registry.register("moto", MotoProtocolHandler::default());
    let _ = registry.register("resource", ResourceProtocolHandler::default());
    registry
}
