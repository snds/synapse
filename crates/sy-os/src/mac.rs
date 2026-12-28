//! The Mac (Stage 2 item 14): notifications with the app's identity, the service as a login item,
//! and the signals that lock it (the screen locking, the Mac going to sleep).
//!
//! Each needs the program to run from inside an app bundle, which on the Mac is what gives it an
//! identity: notifications are refused, and `SMAppService` has nothing to register, without one.
//! Outside a bundle (a development build), each says so and does nothing.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{ClassType, define_class, msg_send};
use objc2_app_kit::{NSWorkspace, NSWorkspaceWillSleepNotification};
use objc2_core_foundation::{CFBoolean, CFNumber, CFString, CFType};
use objc2_foundation::{
    NSBundle, NSDistributedNotificationCenter, NSError, NSNotification, NSString, NSURL,
};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest,
    UNNotificationResponse, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};

/// The app's link scheme (D107). A notification's identifier is the link it opens.
const SCHEME: &str = "sy-app:";

/// Whether this program runs from inside an app bundle, which notifications and login items need.
pub fn in_bundle() -> bool {
    let bundle = NSBundle::mainBundle();
    bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
}

/// Opens one of the app's own links; anything else is ignored.
fn open_link(link: &str) {
    if !link.starts_with(SCHEME) {
        return;
    }
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(link)) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements. The class keeps no state; its one method
    // reads the response, opens the app's own link and calls the completion handler once.
    #[unsafe(super(NSObject))]
    #[name = "SyNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// A click on a notification: open the link it carries, in the app.
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            handler: &block2::DynBlock<dyn Fn()>,
        ) {
            let link = response.notification().request().identifier().to_string();
            open_link(&link);
            handler.call(());
        }
    }
);

/// Asks once to show notifications, and opens a notification's link when it's clicked. Call it
/// on the main thread before the event loop runs.
pub fn notifications_start() -> Result<(), String> {
    if !in_bundle() {
        return Err("notifications need the app bundle".into());
    }
    let center = UNUserNotificationCenter::currentNotificationCenter();
    // SAFETY: `new` on a class with no ivars and NSObject's own initializer returns a fully
    // initialized object.
    let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::class(), new] };
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The center keeps only a weak reference; the delegate lives as long as the service.
    std::mem::forget(delegate);
    let answered = RcBlock::new(|granted: Bool, _error: *mut NSError| {
        if !granted.as_bool() {
            eprintln!("sy-service: notifications are off in System Settings");
        }
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &answered,
    );
    Ok(())
}

/// Shows a notification. `link` (an `sy-app://` link) is what a click opens, and is its
/// identifier, so a second notification for the same item replaces the first.
pub fn notify(title: &str, body: &str, link: &str) -> Result<(), String> {
    if !in_bundle() {
        return Err("notifications need the app bundle".into());
    }
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(link),
        &content,
        None,
    );
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, None);
    Ok(())
}

/// Calls `f` when the screen locks or the Mac is about to sleep, with which it was. Call it on the
/// main thread; `f` runs there.
pub fn on_lock_signals(f: impl Fn(&'static str) + 'static) {
    let f = std::rc::Rc::new(f);
    let g = f.clone();
    let locked = RcBlock::new(move |_n: NonNull<NSNotification>| f("the screen locked"));
    let sleeping = RcBlock::new(move |_n: NonNull<NSNotification>| g("the Mac is going to sleep"));
    let screen = NSDistributedNotificationCenter::defaultCenter();
    // SAFETY: the name is a valid string, there's no object filter or queue, and the block takes
    // the NSNotification the center passes; the returned observer is kept for the service's life.
    let a = unsafe {
        screen.addObserverForName_object_queue_usingBlock(
            Some(&NSString::from_str("com.apple.screenIsLocked")),
            None,
            None,
            &locked,
        )
    };
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: as above, with AppKit's own constant for the notification's name.
    let b = unsafe {
        workspace.addObserverForName_object_queue_usingBlock(
            Some(NSWorkspaceWillSleepNotification),
            None,
            None,
            &sleeping,
        )
    };
    std::mem::forget((a, b));
}

/// Whether the screen is locked, or this login session isn't the one on the screen (another user's
/// is). False when there is no session to ask about, such as over SSH.
///
/// `CGSSessionScreenIsLocked` is in the session's dictionary only while the screen is locked. Apple
/// doesn't document the key, so check it on each new macOS.
pub fn screen_locked() -> bool {
    let Some(session) = objc2_core_graphics::CGSessionCopyCurrentDictionary() else {
        return false;
    };
    let flag = |key: &'static str| {
        let key = CFString::from_static_str(key);
        // SAFETY: the dictionary's keys are CFStrings compared by value, the key outlives the
        // call, and the value is only borrowed while `session` is held.
        let value = unsafe { session.value(std::ptr::from_ref::<CFString>(&key).cast()) };
        let value = value.cast::<CFType>();
        // SAFETY: a value in this dictionary is a CoreFoundation object, or null when absent; it
        // is retained by `session`, which outlives this borrow.
        let value = unsafe { value.as_ref() }?;
        value
            .downcast_ref::<CFBoolean>()
            .map(CFBoolean::value)
            .or_else(|| {
                value
                    .downcast_ref::<CFNumber>()
                    .and_then(CFNumber::as_i32)
                    .map(|n| n != 0)
            })
    };
    flag("CGSSessionScreenIsLocked") == Some(true) || flag("kCGSSessionOnConsoleKey") == Some(false)
}

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

/// Starting at login through `SMAppService` (macOS 13 and later): this app, registered as its own
/// login item. `set` turns it on or off first; the answer is the state: `on`, `off`,
/// `needs approval` (in System Settings → General → Login Items) or `not found`.
pub fn login_item(set: Option<bool>) -> Result<&'static str, String> {
    if !in_bundle() {
        return Err("a login item needs the app bundle".into());
    }
    let class = AnyClass::get(c"SMAppService").ok_or("this macOS has no SMAppService")?;
    // SAFETY: +[SMAppService mainAppService] takes no arguments and returns an SMAppService.
    let service: Retained<AnyObject> = unsafe { msg_send![class, mainAppService] };
    match set {
        Some(true) => {
            // SAFETY: -registerAndReturnError: takes an error out-parameter and returns BOOL.
            let r: Result<(), Retained<NSError>> =
                unsafe { msg_send![&*service, registerAndReturnError: _] };
            r.map_err(|e| e.localizedDescription().to_string())?;
        }
        Some(false) => {
            // SAFETY: -unregisterAndReturnError: takes an error out-parameter and returns BOOL.
            let r: Result<(), Retained<NSError>> =
                unsafe { msg_send![&*service, unregisterAndReturnError: _] };
            r.map_err(|e| e.localizedDescription().to_string())?;
        }
        None => {}
    }
    // SAFETY: -status returns SMAppServiceStatus, an NSInteger.
    let status: isize = unsafe { msg_send![&*service, status] };
    Ok(match status {
        0 => "off",
        1 => "on",
        2 => "needs approval",
        _ => "not found",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_binary_is_not_in_a_bundle_and_says_so() {
        assert!(!in_bundle());
        assert!(notify("t", "b", "sy-app://home").is_err());
        assert!(login_item(None).unwrap_err().contains("bundle"));
    }

    #[test]
    fn only_the_apps_own_links_open() {
        // Anything but the app's scheme is ignored before AppKit is asked.
        open_link("https://example.com");
        open_link("sy://gh-personal/token");
    }
}
