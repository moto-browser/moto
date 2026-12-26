// SPDX-License-Identifier: MPL-2.0

//! Handles initializing WebXR runtime discovery for Moto.

use std::cell::RefCell;

use servo::webxr::WebXrRegistry;
#[cfg(target_os = "windows")]
use servo::webxr::{OpenXrAppInfo, OpenXrDiscovery};

#[cfg_attr(target_os = "windows", expect(clippy::large_enum_variant))]
enum XrDiscovery {
    #[cfg(target_os = "windows")]
    OpenXr(OpenXrDiscovery),
}

pub(crate) struct XrDiscoveryWebXrRegistry {
    xr_discovery: RefCell<Option<XrDiscovery>>,
}

impl XrDiscoveryWebXrRegistry {
    pub(crate) fn new_boxed() -> Box<Self> {
        let xr_discovery = {
            #[cfg(target_os = "windows")]
            {
                let app_info = OpenXrAppInfo::new("Moto", 0, "Servo", 0);
                Some(XrDiscovery::OpenXr(OpenXrDiscovery::new(None, app_info)))
            }
            #[cfg(not(target_os = "windows"))]
            None
        };

        Box::new(Self {
            xr_discovery: RefCell::new(xr_discovery),
        })
    }
}

impl WebXrRegistry for XrDiscoveryWebXrRegistry {
    #[allow(unused_variables)]
    fn register(&self, xr: &mut servo::webxr::MainThreadRegistry) {
        if let Some(xr_discovery) = self.xr_discovery.take() {
            match xr_discovery {
                #[cfg(target_os = "windows")]
                XrDiscovery::OpenXr(discovery) => xr.register(discovery),
            }
        }
    }
}
