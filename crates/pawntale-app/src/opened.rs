// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved games that somebody opens with a double click.
//!
//! Windows and Linux start the app with the file as an argument. macOS starts it without one and sends an event, also to a
//! copy that is already running. winit does not pass this event on, and an application delegate of our own would replace
//! the one that winit needs, although its documentation says something else (0.30.13). So we ask for the event itself.
use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use crate::wake::Waker;

static INBOX: Mutex<Inbox> = Mutex::new(Inbox { files: vec![], waker: None });

struct Inbox {
    files: Vec<PathBuf>,
    waker: Option<Waker>,
}

fn inbox<T>(f: impl FnOnce(&mut Inbox) -> T) -> T {
    f(&mut INBOX.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Events can arrive while the app sleeps.
pub fn wake_with(waker: &Waker) {
    inbox(|i| i.waker = Some(waker.clone()));
}

/// What has been opened since the last time.
pub fn take() -> Vec<PathBuf> {
    inbox(|i| std::mem::take(&mut i.files))
}

#[cfg(target_os = "macos")]
fn put(files: Vec<PathBuf>) {
    let waker = inbox(|i| {
        i.files.extend(files);
        i.waker.clone()
    });
    if let Some(w) = waker {
        w.wake();
    }
}

#[cfg(not(target_os = "macos"))]
pub fn listen() {}

#[cfg(target_os = "macos")]
pub use mac::listen;

#[cfg(target_os = "macos")]
#[allow(unsafe_code, reason = "there is no other way to talk to the system")]
mod mac {
    use std::path::PathBuf;

    use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send, rc::Retained, sel};
    use objc2_foundation::{
        NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter, NSObject, ns_string,
    };

    /// Four letters as a number, which is how Apple names events.
    const fn code(name: [u8; 4]) -> u32 {
        u32::from_be_bytes(name)
    }

    define_class!(
        // SAFETY: NSObject has no rules for its subclasses, and this one has no destructor.
        #[unsafe(super(NSObject))]
        #[name = "PawntaleOpenedFiles"]
        #[ivars = ()]
        struct Listener;

        impl Listener {
            /// Only now AppKit has set its own handlers, and the first event comes right after this.
            #[unsafe(method(ready:))]
            fn ready(&self, _: &NSNotification) {
                let () = self.ivars();
                let manager = NSAppleEventManager::sharedAppleEventManager();
                // SAFETY: the method below takes the two descriptors that the manager sends, and we live for ever.
                let () = unsafe {
                    msg_send![
                        &manager,
                        setEventHandler: self,
                        andSelector: sel!(open:reply:),
                        forEventClass: code(*b"aevt"),
                        andEventID: code(*b"odoc"),
                    ]
                };
            }

            #[unsafe(method(open:reply:))]
            fn open(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                // SAFETY: the method exists since macOS 10.0 and takes a number.
                let files: Option<Retained<NSAppleEventDescriptor>> =
                    unsafe { msg_send![event, paramDescriptorForKeyword: code(*b"----")] };
                let Some(files) = files else { return };
                super::put((1..=files.numberOfItems()).filter_map(|i| path(&*files.descriptorAtIndex(i)?)).collect());
            }
        }
    );

    fn path(file: &NSAppleEventDescriptor) -> Option<PathBuf> {
        Some(file.fileURLValue()?.path()?.to_string().into())
    }

    /// Has to be called after winit has made its event loop, and before that runs.
    pub fn listen() {
        let listener = Listener::alloc().set_ivars(());
        // SAFETY: this is how every NSObject starts its life.
        let listener: Retained<Listener> = unsafe { msg_send![super(listener), init] };
        // SAFETY: the method takes a notification, and the listener is never freed.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &listener,
                sel!(ready:),
                Some(ns_string!("NSApplicationWillFinishLaunchingNotification")),
                None,
            );
        }
        std::mem::forget(listener);
    }
}
