// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app sleeps when nothing happens. Work in other threads wakes it up with this.
use bevy::{
    prelude::*,
    winit::{EventLoopProxyWrapper, WinitUserEvent},
};
use std::sync::Arc;

#[derive(Resource, Clone, Default)]
pub struct Waker(Option<Arc<dyn Fn() + Send + Sync>>);

impl Waker {
    pub fn new(proxy: &EventLoopProxyWrapper) -> Self {
        let proxy = std::sync::Mutex::new((**proxy).clone());
        Self(Some(Arc::new(move || {
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(WinitUserEvent::WakeUp);
            }
        })))
    }

    pub fn wake(&self) {
        if let Some(f) = &self.0 {
            f();
        }
    }
}
