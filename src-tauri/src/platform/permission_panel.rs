//! The floating steps panel and arrow shown over System Settings while the user
//! allows MacrosInSync. macOS has no API for this, so both are our own windows.
//! An app cannot read or click another app's controls before it has
//! Accessibility, so the arrow is placed from the System Settings window frame.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSBox, NSBoxType, NSButton, NSColor, NSFont, NSImage, NSImageView, NSPanel,
    NSScreen, NSTextField, NSTitlePosition, NSView, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindowCollectionBehavior,
    NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSProcessInfo, NSRect, NSSize, NSString};

use super::PermissionGuideContext;

const WIDTH: f64 = 340.0;
const HEADER: f64 = 52.0;
const TEXT_WIDTH: f64 = WIDTH - 72.0;
const ARROW: f64 = 44.0;
/// Where the "+" under the app list sits in the System Settings window.
const PLUS_FROM_LEFT: f64 = 262.0;
const PLUS_FROM_BOTTOM: f64 = 31.0;
const FLOATING_LEVEL: isize = 3;

static CLOSED: AtomicBool = AtomicBool::new(true);

struct Panel {
    panel: Retained<NSPanel>,
    arrow: Retained<NSPanel>,
    highlights: Vec<Retained<NSBox>>,
    title: Retained<NSTextField>,
    _target: Retained<Target>,
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MISPermissionPanelTarget"]
    struct Target;

    impl Target {
        #[unsafe(method(closePanel:))]
        fn close_panel(&self, _sender: Option<&AnyObject>) {
            close();
        }
    }
);

/// The macOS 27.3 flow goes through System & App Protection Override.
fn steps() -> &'static [&'static str] {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    if (version.majorVersion, version.minorVersion) >= (27, 3) {
        &[
            "Click + below the app list",
            "Choose MacrosInSync under Recently Requested",
            "Click Override System Protections",
            "Read and click OK for each warning, then click Allow System & App Protection Override",
            "Use Touch ID, or click Use Password..., enter your password and click Modify Settings",
        ]
    } else {
        &[
            "Find MacrosInSync in the list, or click + and add it from Applications",
            "Turn on MacrosInSync",
            "Use Touch ID, or enter your password",
        ]
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

fn floating_panel(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSPanel> {
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        frame,
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // The panel is owned here, so AppKit must not release it on close.
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setLevel(FLOATING_LEVEL);
    panel.setHidesOnDeactivate(false);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    panel
}

fn label(mtm: MainThreadMarker, text: &str, size: f64, bold: bool) -> Retained<NSTextField> {
    let field = NSTextField::wrappingLabelWithString(&NSString::from_str(text), mtm);
    let font = if bold {
        NSFont::boldSystemFontOfSize(size)
    } else {
        NSFont::systemFontOfSize(size)
    };
    field.setFont(Some(&font));
    field.setSelectable(false);
    field
}

fn filled_box(
    mtm: MainThreadMarker,
    frame: NSRect,
    radius: f64,
    color: &NSColor,
) -> Retained<NSBox> {
    let view = NSBox::initWithFrame(NSBox::alloc(mtm), frame);
    view.setBoxType(NSBoxType::Custom);
    view.setTitlePosition(NSTitlePosition::NoTitle);
    view.setBorderWidth(0.0);
    view.setCornerRadius(radius);
    view.setFillColor(color);
    view
}

fn build(mtm: MainThreadMarker) -> Panel {
    let target: Retained<Target> = unsafe { msg_send![Target::alloc(mtm), init] };

    // Rows are as tall as their text, so nothing is clipped or scrolls.
    let rows: Vec<(Retained<NSTextField>, f64)> = steps()
        .iter()
        .map(|text| {
            let field = label(mtm, text, 13.0, false);
            field.setPreferredMaxLayoutWidth(TEXT_WIDTH);
            let height = field.sizeThatFits(NSSize::new(TEXT_WIDTH, 400.0)).height;
            (field, height.ceil())
        })
        .collect();
    let height = HEADER + rows.iter().map(|(_, h)| h + 22.0).sum::<f64>() + 10.0;

    let panel = floating_panel(mtm, rect(48.0, 200.0, WIDTH, height));
    panel.setMovableByWindowBackground(true);
    panel.setHasShadow(true);

    let background = NSVisualEffectView::initWithFrame(
        NSVisualEffectView::alloc(mtm),
        rect(0.0, 0.0, WIDTH, height),
    );
    background.setMaterial(NSVisualEffectMaterial::Popover);
    background.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    background.setState(NSVisualEffectState::Active);
    background.setWantsLayer(true);
    unsafe {
        let layer: *const AnyObject = msg_send![&*background, layer];
        if let Some(layer) = layer.as_ref() {
            let _: () = msg_send![layer, setCornerRadius: 18.0f64];
            let _: () = msg_send![layer, setMasksToBounds: true];
        }
    }
    panel.setContentView(Some(&background));
    let content: &NSView = &background;

    let back = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str("‹"),
            Some(&target),
            Some(sel!(closePanel:)),
            mtm,
        )
    };
    back.setFrame(rect(12.0, height - 40.0, 32.0, 28.0));
    back.setToolTip(Some(&NSString::from_str("Close this guide")));
    content.addSubview(&back);

    let title = label(mtm, "Allow MacrosInSync", 15.0, true);
    title.setFrame(rect(52.0, height - 37.0, WIDTH - 64.0, 20.0));
    content.addSubview(&title);

    let mut highlights = Vec::new();
    let mut top = height - HEADER;
    for (index, (field, text_height)) in rows.into_iter().enumerate() {
        let row_height = text_height + 16.0;
        let highlight = filled_box(
            mtm,
            rect(10.0, top - row_height, WIDTH - 20.0, row_height),
            10.0,
            &NSColor::controlAccentColor().colorWithAlphaComponent(0.22),
        );
        content.addSubview(&highlight);
        highlights.push(highlight);

        let badge = filled_box(
            mtm,
            rect(20.0, top - 30.0, 22.0, 22.0),
            11.0,
            &NSColor::quaternaryLabelColor(),
        );
        content.addSubview(&badge);
        let number = label(mtm, &(index + 1).to_string(), 11.0, true);
        number.setFrame(rect(
            if index < 9 { 27.0 } else { 23.0 },
            top - 26.0,
            16.0,
            14.0,
        ));
        content.addSubview(&number);

        field.setFrame(rect(54.0, top - 8.0 - text_height, TEXT_WIDTH, text_height));
        content.addSubview(&field);
        top -= row_height + 6.0;
    }

    let arrow = floating_panel(mtm, rect(0.0, 0.0, ARROW, ARROW));
    arrow.setIgnoresMouseEvents(true);
    if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str("arrowshape.down.fill"),
        None,
    ) {
        let view = NSImageView::imageViewWithImage(&image, mtm);
        view.setImageScaling(objc2_app_kit::NSImageScaling::ScaleProportionallyUpOrDown);
        view.setContentTintColor(Some(&NSColor::systemBlueColor()));
        view.setFrame(rect(0.0, 0.0, ARROW, ARROW));
        arrow.setContentView(Some(&view));
    }

    Panel {
        panel,
        arrow,
        highlights,
        title,
        _target: target,
    }
}

pub fn is_open() -> bool {
    !CLOSED.load(Ordering::SeqCst)
}

/// Must run on the main thread; does nothing anywhere else.
pub fn show() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    close();
    let guide = build(mtm);
    guide.panel.orderFrontRegardless();
    PANEL.with(|slot| *slot.borrow_mut() = Some(guide));
    CLOSED.store(false, Ordering::SeqCst);
}

pub fn close() {
    CLOSED.store(true, Ordering::SeqCst);
    PANEL.with(|slot| {
        // Kept until the next `show`: this can run inside the button's action.
        if let Some(guide) = slot.borrow().as_ref() {
            guide.arrow.orderOut(None);
            guide.panel.orderOut(None);
        }
    });
}

/// Follows System Settings: moves the panel beside it, highlights the current
/// step and points at "+" while the app list is in front.
pub fn update(context: &PermissionGuideContext) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if !is_open() {
        return;
    }
    PANEL.with(|slot| {
        let slot = slot.borrow();
        let Some(guide) = slot.as_ref() else {
            return;
        };
        let last = guide.highlights.len() - 1;
        let current = if context.auth_prompt_visible {
            last
        } else if context.sheet_open {
            1.min(last)
        } else {
            0
        };
        for (index, highlight) in guide.highlights.iter().enumerate() {
            highlight.setHidden(context.accessibility || index != current);
        }
        if context.accessibility {
            guide
                .title
                .setStringValue(&NSString::from_str("MacrosInSync is allowed"));
        }

        // CoreGraphics measures from the top of the primary screen, AppKit from
        // its bottom.
        let screens = NSScreen::screens(mtm);
        let (Some(primary), Some((x, y, width, height))) =
            (screens.firstObject(), context.settings_frame)
        else {
            guide.arrow.orderOut(None);
            return;
        };
        let top = primary.frame().size.height - f64::from(y);
        let size = guide.panel.frame().size;
        guide.panel.setFrameOrigin(NSPoint::new(
            (f64::from(x) - size.width - 12.0).max(12.0),
            top - size.height,
        ));

        let wide_enough = f64::from(width) > PLUS_FROM_LEFT + ARROW;
        if wide_enough && !context.accessibility && !context.sheet_open && current == 0 {
            guide.arrow.setFrameOrigin(NSPoint::new(
                f64::from(x) + PLUS_FROM_LEFT - ARROW / 2.0,
                top - f64::from(height) + PLUS_FROM_BOTTOM + 14.0,
            ));
            guide.arrow.orderFrontRegardless();
        } else {
            guide.arrow.orderOut(None);
        }
    });
}
