use core::ffi::{c_int, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::avformat::AVIOInterruptCB;

#[derive(Clone, Debug, Default)]
pub struct Interrupt(Arc<AtomicBool>);

impl Interrupt {
    #[must_use]
    pub fn new() -> Interrupt {
        Interrupt::default()
    }

    pub fn interrupt(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub(crate) fn callback(&self) -> AVIOInterruptCB {
        AVIOInterruptCB {
            callback: Some(interrupted),
            opaque: Arc::as_ptr(&self.0).cast_mut().cast(),
        }
    }
}

unsafe extern "C" fn interrupted(opaque: *mut c_void) -> c_int {
    let flag = unsafe { &*opaque.cast::<AtomicBool>() };
    c_int::from(flag.load(Ordering::Acquire))
}
