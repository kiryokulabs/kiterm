#[cfg(target_os = "macos")]
fn main() {
    if std::env::var_os("KITERM_TEST_NATIVE_MENU").is_none() {
        println!("Native AppKit menu check skipped; run with KITERM_TEST_NATIVE_MENU=1.");
        return;
    }
    use kiterm_platform::{SettingsMenu, SettingsMenuAction};
    use objc2::{sel, AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::NSString;
    use std::{cell::Cell, rc::Rc};

    let mtm = MainThreadMarker::new().unwrap();
    kiterm_platform::set_application_name("Kiterm");
    let app = NSApplication::sharedApplication(mtm);
    kiterm_platform::set_application_icon(include_bytes!("../../../assets/icon/kiterm.png"))
        .unwrap();
    assert!(app.applicationIconImage().unwrap().isValid());
    let data =
        objc2_foundation::NSData::with_bytes(include_bytes!("../../../assets/icon/kiterm.icns"));
    let bundle_icon =
        objc2_app_kit::NSImage::initWithData(objc2_app_kit::NSImage::alloc(), &data).unwrap();
    assert!(bundle_icon.isValid(), "Bundled ICNS must decode in AppKit");

    let bar = NSMenu::new(mtm);
    let parent = NSMenuItem::new(mtm);
    let menu = NSMenu::new(mtm);
    // Stand in for winit's existing standard menu; verify it is not replaced.
    let about = NSMenuItem::new(mtm);
    about.setTitle(&NSString::from_str("About Kiterm"));
    menu.addItem(&about);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    let quit = NSMenuItem::new(mtm);
    quit.setTitle(&NSString::from_str("Quit Kiterm"));
    unsafe {
        quit.setAction(Some(sel!(terminate:)));
    }
    quit.setKeyEquivalent(&NSString::from_str("q"));
    menu.addItem(&quit);
    parent.setSubmenu(Some(&menu));
    bar.addItem(&parent);
    app.setMainMenu(Some(&bar));

    let wakes = Rc::new(Cell::new(0));
    let callback_wakes = wakes.clone();
    let installed = SettingsMenu::install(move || callback_wakes.set(callback_wakes.get() + 1))
        .unwrap()
        .unwrap();
    assert_eq!(menu.numberOfItems(), 6);
    assert_eq!(menu.itemAtIndex(0).unwrap(), about);
    assert_eq!(menu.itemAtIndex(5).unwrap(), quit);
    assert_eq!(
        menu.itemAtIndex(2).unwrap().title().to_string(),
        "Settings…"
    );
    assert_eq!(
        menu.itemAtIndex(3).unwrap().title().to_string(),
        "Reload Configuration"
    );
    assert!(menu.itemAtIndex(2).unwrap().keyEquivalent().is_empty());
    assert!(menu.itemAtIndex(3).unwrap().keyEquivalent().is_empty());
    menu.performActionForItemAtIndex(2);
    assert_eq!(
        installed.take_actions(),
        vec![SettingsMenuAction::OpenSettings]
    );
    assert!(
        installed.take_actions().is_empty(),
        "Each click must dispatch only once"
    );
    menu.performActionForItemAtIndex(3);
    assert_eq!(
        installed.take_actions(),
        vec![SettingsMenuAction::ReloadConfiguration]
    );
    assert!(
        quit.keyEquivalent().is_empty(),
        "Native Cmd+Q must not bypass configurable dispatch"
    );
    menu.performActionForItemAtIndex(5);
    assert_eq!(installed.take_actions(), vec![SettingsMenuAction::Quit]);
    assert_eq!(wakes.get(), 3, "All actions must wake an idle event loop");
    drop(installed);
    assert_eq!(menu.numberOfItems(), 3);
    assert_eq!(menu.itemAtIndex(0).unwrap(), about);
    assert_eq!(menu.itemAtIndex(2).unwrap(), quit);
    assert_eq!(quit.action(), Some(sel!(terminate:)));
    assert_eq!(quit.keyEquivalent().to_string(), "q");
    println!("Native AppKit menu installation, actions, wakeup and cleanup passed.");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("Native global application menu is currently macOS-only.");
}
