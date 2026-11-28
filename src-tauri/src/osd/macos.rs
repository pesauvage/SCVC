//! macOS OSD: a borderless, non-activating `NSPanel` with a HUD blur background.
//! It joins every Space, shows above full-screen apps and lets clicks through.

use std::cell::RefCell;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSBezierPath, NSColor, NSEvent, NSFont, NSImage, NSImageAlignment,
    NSImageResizingMode, NSImageScaling, NSImageSymbolConfiguration, NSImageView, NSPanel,
    NSScreen, NSTextField, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView, NSWindowCollectionBehavior, NSWindowStyleMask,
    NSWorkspace,
};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::{kCAMediaTimingFunctionLinear, CALayer, CAMediaTimingFunction, CATransaction};

use super::{truncate, OsdContent, OsdIcon};

const HEIGHT: f64 = 52.0;
const VOLUME_WIDTH: f64 = 260.0;
const MESSAGE_WIDTH: f64 = 340.0;
const PADDING: f64 = 16.0;
const ICON_SIZE: f64 = 22.0;
/// Wide enough for the widest glyph (speaker with three waves), so that no
/// symbol is scaled down and the speaker never moves.
const ICON_WIDTH: f64 = 30.0;
const CORNER_RADIUS: f64 = 14.0;
const BAR_HEIGHT: f64 = 6.0;
/// About one key-repeat interval, so a held volume key moves the bar continuously.
const BAR_ANIMATION_SECS: f64 = 0.1;
/// `NSImageResizingModeStretch` (no named constant in objc2-app-kit).
const RESIZE_STRETCH: NSImageResizingMode = NSImageResizingMode(1);
/// Distance between the bubble and the bottom of the usable screen area.
const BOTTOM_MARGIN: f64 = 96.0;
/// `NSStatusWindowLevel`: above normal and floating windows.
const STATUS_WINDOW_LEVEL: isize = 25;
/// `NSFontWeightMedium`.
const WEIGHT_MEDIUM: f64 = 0.23;
const MAX_TEXT_CHARS: usize = 40;

struct Osd {
    panel: Retained<NSPanel>,
    icon: Retained<NSImageView>,
    /// Volume bar: a view hosting two Core Animation layers (track and fill).
    /// The fill is animated by Core Animation so that a held key moves it
    /// smoothly; `NSProgressIndicator` lagged and AppKit's animator did nothing.
    bar: Retained<NSView>,
    track: Retained<CALayer>,
    fill: Retained<CALayer>,
    label: Retained<NSTextField>,
    /// The bubble currently shows the volume bar (animate only from a shown value).
    showing_volume: bool,
}

thread_local! {
    // AppKit objects are main-thread only; the panel is created once and reused.
    static OSD: RefCell<Option<Osd>> = const { RefCell::new(None) };
}

pub fn show(content: &OsdContent) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    OSD.with(|cell| {
        let mut slot = cell.borrow_mut();
        let osd = slot.get_or_insert_with(|| Osd::new(mtm));
        osd.update(content, mtm);
    });
}

pub fn hide() {
    OSD.with(|cell| {
        if let Some(osd) = cell.borrow().as_ref() {
            osd.panel.orderOut(None);
        }
    });
}

impl Osd {
    fn new(mtm: MainThreadMarker) -> Self {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(VOLUME_WIDTH, HEIGHT));
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            frame,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setFloatingPanel(true);
        panel.setHidesOnDeactivate(false);
        panel.setLevel(STATUS_WINDOW_LEVEL);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setIgnoresMouseEvents(true);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);

        let background = NSVisualEffectView::new(mtm);
        background.setMaterial(NSVisualEffectMaterial::HUDWindow);
        background.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        background.setState(NSVisualEffectState::Active);
        background.setMaskImage(Some(&rounded_mask()));
        // Layer-backed views animate on the render server (smooth volume bar).
        background.setWantsLayer(true);
        panel.setContentView(Some(&background));

        let icon = NSImageView::new(mtm);
        icon.setContentTintColor(Some(&NSColor::labelColor()));
        icon.setImageAlignment(NSImageAlignment::AlignLeft);
        icon.setImageScaling(NSImageScaling::ScaleNone);
        icon.setSymbolConfiguration(Some(
            &NSImageSymbolConfiguration::configurationWithPointSize_weight(17.0, WEIGHT_MEDIUM),
        ));
        background.addSubview(&icon);

        let bar = NSView::new(mtm);
        bar.setWantsLayer(true);
        background.addSubview(&bar);
        let track = CALayer::new();
        track.setCornerRadius(BAR_HEIGHT / 2.0);
        let fill = CALayer::new();
        fill.setCornerRadius(BAR_HEIGHT / 2.0);
        if let Some(host) = bar.layer() {
            host.addSublayer(&track);
            host.addSublayer(&fill);
        }

        let label = NSTextField::labelWithString(&NSString::from_str(""), mtm);
        label.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            15.0,
            WEIGHT_MEDIUM,
        )));
        label.setTextColor(Some(&NSColor::labelColor()));
        background.addSubview(&label);

        Self { panel, icon, bar, track, fill, label, showing_volume: false }
    }

    fn update(&mut self, content: &OsdContent, mtm: MainThreadMarker) {
        let mid_y = HEIGHT / 2.0;
        let icon_frame = NSRect::new(
            NSPoint::new(PADDING, mid_y - ICON_SIZE / 2.0),
            NSSize::new(ICON_WIDTH, ICON_SIZE),
        );
        self.icon.setFrame(icon_frame);
        let text_x = PADDING + ICON_WIDTH + 8.0;

        let width = match content {
            OsdContent::Volume(percent) => {
                let percent = (*percent).min(100);
                self.icon.setImage(symbol(volume_symbol(percent)).as_deref());
                let label_width = 48.0;
                let bar_width = VOLUME_WIDTH - text_x - label_width - PADDING - 8.0;
                self.set_bar(text_x, bar_width, percent);
                self.set_label(&format!("{percent} %"), text_x + bar_width + 8.0, label_width);
                VOLUME_WIDTH
            }
            OsdContent::Message { icon, text } => {
                self.icon.setImage(symbol(message_symbol(*icon)).as_deref());
                self.bar.setHidden(true);
                self.showing_volume = false;
                let label_width = MESSAGE_WIDTH - text_x - PADDING;
                self.set_label(&truncate(text, MAX_TEXT_CHARS), text_x, label_width);
                MESSAGE_WIDTH
            }
        };

        // Resizing redraws the whole bubble: only do it when the frame changes.
        let frame = bubble_frame(width, mtm);
        if !self.panel.isVisible() || self.panel.frame() != frame {
            self.panel.setFrame_display(frame, true);
            // The shadow follows the window's opaque shape, which changes with its width.
            self.panel.invalidateShadow();
        }
        self.panel.orderFrontRegardless();
    }

    fn set_bar(&mut self, x: f64, width: f64, percent: u8) {
        let y = HEIGHT / 2.0 - BAR_HEIGHT / 2.0;
        self.bar.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(width, BAR_HEIGHT)));
        self.bar.setHidden(false);

        // Track and colours never animate. Dynamic colours are resolved on each
        // update, so they follow the light or dark appearance.
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let origin = NSPoint::new(0.0, 0.0);
        self.track.setFrame(NSRect::new(origin, NSSize::new(width, BAR_HEIGHT)));
        self.track.setBackgroundColor(Some(&NSColor::tertiaryLabelColor().CGColor()));
        self.fill.setBackgroundColor(Some(&NSColor::labelColor().CGColor()));
        CATransaction::commit();

        // Each change starts from where the fill is on screen, at a constant
        // speed, so successive key repeats chain into one continuous movement.
        let animate = self.showing_volume && self.panel.isVisible() && !reduce_motion();
        CATransaction::begin();
        if animate {
            CATransaction::setAnimationDuration(BAR_ANIMATION_SECS);
            let linear = CAMediaTimingFunction::functionWithName(unsafe { kCAMediaTimingFunctionLinear });
            CATransaction::setAnimationTimingFunction(Some(&linear));
        } else {
            CATransaction::setDisableActions(true);
        }
        let fill_width = width * f64::from(percent) / 100.0;
        self.fill.setFrame(NSRect::new(origin, NSSize::new(fill_width, BAR_HEIGHT)));
        CATransaction::commit();
        self.showing_volume = true;
    }

    fn set_label(&self, text: &str, x: f64, width: f64) {
        self.label.setStringValue(&NSString::from_str(text));
        let height = self.label.fittingSize().height;
        self.label.setFrame(NSRect::new(
            NSPoint::new(x, (HEIGHT - height) / 2.0),
            NSSize::new(width, height),
        ));
    }
}

/// System Settings → Accessibility → Display → Reduce motion.
fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Stretchable rounded-rectangle mask for the blur view. Clipping the view's
/// layer instead leaves the window's rectangular edge visible at the corners.
fn rounded_mask() -> Retained<NSImage> {
    let side = CORNER_RADIUS * 2.0 + 1.0;
    let draw = RcBlock::new(|rect: NSRect| -> Bool {
        NSColor::blackColor().set();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, CORNER_RADIUS, CORNER_RADIUS)
            .fill();
        Bool::YES
    });
    let mask = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(side, side), false, &draw);
    mask.setCapInsets(NSEdgeInsets {
        top: CORNER_RADIUS,
        left: CORNER_RADIUS,
        bottom: CORNER_RADIUS,
        right: CORNER_RADIUS,
    });
    mask.setResizingMode(RESIZE_STRETCH);
    mask
}

/// Bottom-centre of the usable area of the screen that contains the mouse.
fn bubble_frame(width: f64, mtm: MainThreadMarker) -> NSRect {
    let mouse = NSEvent::mouseLocation();
    let screens = NSScreen::screens(mtm);
    let screen = screens
        .iter()
        .find(|s| contains(s.frame(), mouse))
        .or_else(|| NSScreen::mainScreen(mtm));
    let area = screen.map(|s| s.visibleFrame()).unwrap_or(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(1440.0, 900.0),
    ));
    NSRect::new(
        NSPoint::new(
            area.origin.x + (area.size.width - width) / 2.0,
            area.origin.y + BOTTOM_MARGIN,
        ),
        NSSize::new(width, HEIGHT),
    )
}

fn contains(rect: NSRect, p: NSPoint) -> bool {
    p.x >= rect.origin.x
        && p.x < rect.origin.x + rect.size.width
        && p.y >= rect.origin.y
        && p.y < rect.origin.y + rect.size.height
}

fn symbol(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
}

/// Discrete glyphs, shown left-aligned and unscaled: the speaker stays put
/// and the waves appear one by one. (A variable symbol would grey out the
/// inactive waves instead of hiding them.)
fn volume_symbol(percent: u8) -> &'static str {
    match percent {
        0 => "speaker.fill",
        1..=33 => "speaker.wave.1.fill",
        34..=66 => "speaker.wave.2.fill",
        _ => "speaker.wave.3.fill",
    }
}

fn message_symbol(icon: OsdIcon) -> &'static str {
    match icon {
        OsdIcon::Play => "play.fill",
        OsdIcon::Pause => "pause.fill",
        OsdIcon::Next => "forward.fill",
        OsdIcon::Previous => "backward.fill",
        OsdIcon::Warning => "exclamationmark.triangle.fill",
    }
}
