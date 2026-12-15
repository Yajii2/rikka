use rikka_compositor_protocols::rikka_shadow_manager_v1::RikkaShadowManagerV1;
use rikka_compositor_protocols::rikka_shadow_v1::RikkaShadowV1;
use rikka_compositor_server::{DisplayHandle, Module};

use super::host::ShadowHost;
use super::protocol;

#[derive(Debug, Clone, Copy, Default)]
pub struct ShadowProtocols;

impl<S: ShadowHost> Module<S> for ShadowProtocols {
    fn install(self, display: &DisplayHandle<S>) {
        display.serve::<RikkaShadowManagerV1>(protocol::manager);
        display
            .serve::<RikkaShadowV1>(protocol::request)
            .destroyed(protocol::destroyed);
        display.global::<RikkaShadowManagerV1>().publish();
    }
}
