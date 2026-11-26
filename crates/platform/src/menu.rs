//! Extend the OS application menu; keyboard shortcuts stay in the app dispatcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsMenuAction {
    OpenSettings,
    ReloadConfiguration,
}

#[cfg(target_os = "macos")]
mod macos {
    use super::SettingsMenuAction;
    use anyhow::{Context, Result};
    use objc2::{
        define_class, msg_send, rc::Retained, sel, DefinedClass, MainThreadMarker, MainThreadOnly,
    };
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
    use std::sync::mpsc::{self, Receiver, Sender};

    struct TargetIvars {
        sender: Sender<SettingsMenuAction>,
        wake: Box<dyn Fn()>,
    }

    define_class!(
        // SAFETY: NSObject has no additional subclassing requirements. AppKit invokes
        // these selectors on the main thread with the originating NSMenuItem.
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[name = "KitermSettingsMenuTarget"]
        #[ivars = TargetIvars]
        struct Target;

        unsafe impl NSObjectProtocol for Target {}

        impl Target {
            #[unsafe(method(kitermOpenSettings:))]
            fn open_settings(&self, _sender: &NSMenuItem) {
                self.send(SettingsMenuAction::OpenSettings);
            }
            #[unsafe(method(kitermReloadConfiguration:))]
            fn reload_configuration(&self, _sender: &NSMenuItem) {
                self.send(SettingsMenuAction::ReloadConfiguration);
            }
        }
    );

    impl Target {
        fn send(&self, action: SettingsMenuAction) {
            if self.ivars().sender.send(action).is_ok() {
                (self.ivars().wake)();
            }
        }
    }

    pub struct SettingsMenu {
        // NSMenuItem.target is weak. Retain it until after removing our menu items.
        _target: Retained<Target>,
        menu: Retained<NSMenu>,
        items: Vec<Retained<NSMenuItem>>,
        events: Receiver<SettingsMenuAction>,
    }
    impl SettingsMenu {
        pub fn install(wake: impl Fn() + 'static) -> Result<Option<Self>> {
            let mtm = MainThreadMarker::new().context("Native menus require the main thread")?;
            let app = NSApplication::sharedApplication(mtm);
            let menu = app
                .mainMenu()
                .and_then(|bar| bar.itemAtIndex(0))
                .and_then(|item| item.submenu())
                .context("The native application menu has not been initialized")?;
            let (sender, events) = mpsc::channel();
            let target = Target::alloc(mtm).set_ivars(TargetIvars {
                sender,
                wake: Box::new(wake),
            });
            // SAFETY: NSObject.init initializes our NSObject subclass with its ivars set.
            let target: Retained<Target> = unsafe { msg_send![super(target), init] };
            let mut items = Vec::new();
            let base = menu.numberOfItems().min(2);
            for (index, (title, selector)) in [
                ("Settings…", sel!(kitermOpenSettings:)),
                ("Reload Configuration", sel!(kitermReloadConfiguration:)),
            ]
            .into_iter()
            .enumerate()
            {
                // Empty key equivalents deliberately avoid intercepting configurable
                // keyboard bindings or triggering actions twice through AppKit/winit.
                // SAFETY: Both selectors are implemented above with NSMenuItem arguments;
                // target stays retained by SettingsMenu for every item's lifetime.
                let item = unsafe {
                    let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &NSString::from_str(title),
                        Some(selector),
                        &NSString::from_str(""),
                    );
                    item.setTarget(Some(&target));
                    item
                };
                menu.insertItem_atIndex(&item, base + index as isize);
                items.push(item);
            }
            let separator = NSMenuItem::separatorItem(mtm);
            menu.insertItem_atIndex(&separator, base + 2);
            items.push(separator);
            Ok(Some(Self {
                _target: target,
                menu,
                items,
                events,
            }))
        }
        pub fn take_actions(&self) -> Vec<SettingsMenuAction> {
            self.events.try_iter().collect()
        }
    }
    impl Drop for SettingsMenu {
        fn drop(&mut self) {
            for item in &self.items {
                self.menu.removeItem(item);
            }
        }
    }
}
#[cfg(target_os = "macos")]
pub use macos::SettingsMenu;

// Linux desktops don't universally have a global OS menu bar. Keep AppKit out
// of the portable core; existing settings shortcuts remain available there.
#[cfg(not(target_os = "macos"))]
pub struct SettingsMenu;
#[cfg(not(target_os = "macos"))]
impl SettingsMenu {
    pub fn install(_wake: impl Fn() + 'static) -> anyhow::Result<Option<Self>> {
        Ok(None)
    }
    pub fn take_actions(&self) -> Vec<SettingsMenuAction> {
        Vec::new()
    }
}
