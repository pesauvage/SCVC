//! macOS OSD: a borderless, non-activating `NSPanel` with a HUD blur background.
//! It joins every Space, shows above full-screen apps and lets clicks through.
//! It fades in and out by changing the window's alpha from a timer.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::time::Instant;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearanceCustomization, NSBackingStoreType, NSBezierPath, NSColor,
    NSEvent, NSFont, NSImage, NSImageAlignment, NSImageResizingMode, NSImageScaling,
    NSImageSymbolConfiguration, NSImageView, NSLineBreakMode, NSPanel, NSScreen, NSTextField,
    NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{
    NSEdgeInsets, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize, NSString, NSTimer,
};
use objc2_quartz_core::{kCAMediaTimingFunctionLinear, CALayer, CAMediaTimingFunction, CATransaction};

use super::{is_current, OsdContent, OsdIcon, FADE_IN_SECS, FADE_OUT_SECS};

/// Height of a one-line bubble (a multi-line error is taller).
const HEIGHT: f64 = 52.0;
/// Width of the volume bubble, and the narrowest a message bubble gets.
const VOLUME_WIDTH: f64 = 260.0;
/// Widest a message bubble gets: room for a 40-character title.
const MAX_WIDTH: f64 = 480.0;
const PADDING: f64 = 16.0;
/// Top and bottom margin of a multi-line error.
const VERTICAL_PADDING: f64 = 13.0;
const GAP: f64 = 8.0;
const ICON_SIZE: f64 = 22.0;
/// Wide enough for the widest glyph (speaker with three waves), so that no
/// symbol is scaled down and the speaker never moves.
const ICON_WIDTH: f64 = 30.0;
const TEXT_X: f64 = PADDING + ICON_WIDTH + GAP;
/// Room taken by everything but the text in a message bubble.
const CHROME_WIDTH: f64 = TEXT_X + PADDING;
const PERCENT_WIDTH: f64 = 48.0;
const ERROR_MAX_LINES: isize = 3;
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
const FONT_SIZE: f64 = 15.0;
/// Fade steps: one per frame at 60 Hz, only while a fade runs.
const FADE_STEP_SECS: f64 = 1.0 / 60.0;

struct Osd {
    panel: Retained<NSPanel>,
    icon: Retained<NSImageView>,
    /// Volume bar: a view hosting two Core Animation layers (track and fill).
    /// The fill is animated by Core Animation so that a held key moves it
    /// smoothly; `NSProgressIndicator` lagged and AppKit's animator did nothing.
    bar: Retained<NSView>,
    track: Retained<CALayer>,
    fill: Retained<CALayer>,
    /// One line: the volume percentage or a message (cut with « … » if it
    /// still does not fit).
    label: Retained<NSTextField>,
    /// Errors, on up to three lines.
    wrapping_label: Retained<NSTextField>,
    /// The bubble currently shows the volume bar (animate only from a shown value).
    showing_volume: bool,
    fade: Option<Fade>,
    /// Steps [`Osd::fade`]; runs only while a fade does.
    fade_timer: Option<Retained<NSTimer>>,
}

/// A change of the window's alpha in progress, stepped by a timer: a show
/// during a fade-out turns it around from the current alpha, and the panel
/// is only ordered out once fully faded.
struct Fade {
    from: f64,
    to: f64,
    started: Instant,
    seconds: f64,
    /// For a fade-out: the show it ends. The panel is ordered out at the end
    /// only if no later show came.
    hides: Option<u64>,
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

/// Fades the bubble out, unless a show for a later `generation` comes first.
pub fn hide(generation: u64) {
    OSD.with(|cell| {
        if let Some(osd) = cell.borrow_mut().as_mut() {
            osd.fade_out(generation);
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
        // No system ordering animation: after an `orderOut`, it delayed the
        // next appearance by about 0.2 s and swallowed its fade-in.
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);

        let background = NSVisualEffectView::new(mtm);
        background.setMaterial(NSVisualEffectMaterial::HUDWindow);
        background.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        background.setState(NSVisualEffectState::Active);
        background.setMaskImage(Some(&rounded_mask()));
        // Layer-backed views animate on the render server (smooth volume bar).
        background.setWantsLayer(true);
        panel.setContentView(Some(&background));

        let icon = NSImageView::new(mtm);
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

        let font = NSFont::monospacedDigitSystemFontOfSize_weight(FONT_SIZE, WEIGHT_MEDIUM);
        let label = NSTextField::labelWithString(&NSString::from_str(""), mtm);
        label.setFont(Some(&font));
        label.setTextColor(Some(&NSColor::labelColor()));
        label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        background.addSubview(&label);

        let wrapping_label = NSTextField::wrappingLabelWithString(&NSString::from_str(""), mtm);
        wrapping_label.setFont(Some(&font));
        wrapping_label.setTextColor(Some(&NSColor::labelColor()));
        wrapping_label.setSelectable(false);
        wrapping_label.setMaximumNumberOfLines(ERROR_MAX_LINES);
        background.addSubview(&wrapping_label);

        Self {
            panel,
            icon,
            bar,
            track,
            fill,
            label,
            wrapping_label,
            showing_volume: false,
            fade: None,
            fade_timer: None,
        }
    }

    fn update(&mut self, content: &OsdContent, mtm: MainThreadMarker) {
        let (width, height) = match content {
            OsdContent::Volume(percent) => {
                let percent = (*percent).min(100);
                self.set_icon(volume_symbol(percent), &NSColor::labelColor());
                self.wrapping_label.setHidden(true);
                let bar_width = VOLUME_WIDTH - TEXT_X - GAP - PERCENT_WIDTH - PADDING;
                self.set_bar(TEXT_X, bar_width, percent);
                self.set_line(&format!("{percent} %"), TEXT_X + bar_width + GAP, PERCENT_WIDTH);
                (VOLUME_WIDTH, HEIGHT)
            }
            OsdContent::Message { icon, text } => {
                self.set_icon(message_symbol(*icon), &NSColor::labelColor());
                self.hide_bar();
                self.wrapping_label.setHidden(true);
                let text_width = self.line_width(text).min(MAX_WIDTH - CHROME_WIDTH);
                let width = (CHROME_WIDTH + text_width).max(VOLUME_WIDTH);
                self.set_line(text, TEXT_X, width - CHROME_WIDTH);
                (width, HEIGHT)
            }
            OsdContent::Error(text) => {
                self.set_icon("exclamationmark.triangle.fill", &NSColor::systemOrangeColor());
                self.hide_bar();
                self.label.setHidden(true);
                self.set_wrapped(text)
            }
        };
        self.icon.setFrame(NSRect::new(
            NSPoint::new(PADDING, (height - ICON_SIZE) / 2.0),
            NSSize::new(ICON_WIDTH, ICON_SIZE),
        ));
        self.present(bubble_frame(width, height, mtm));
    }

    /// Puts the bubble on screen at `frame`, fading it in if it was hidden
    /// or fading out.
    fn present(&mut self, frame: NSRect) {
        let visible = self.panel.isVisible();
        // Resizing redraws the whole bubble: only do it when the frame changes.
        if !visible || self.panel.frame() != frame {
            self.panel.setFrame_display(frame, true);
            // The shadow follows the window's opaque shape, which changes with its size.
            self.panel.invalidateShadow();
        }
        let animate = !reduce_motion();
        if !visible {
            self.panel.setAlphaValue(if animate { 0.0 } else { 1.0 });
        }
        self.panel.orderFrontRegardless();

        let fading_in = self.fade.as_ref().is_some_and(|fade| fade.to >= 1.0);
        if !fading_in && self.panel.alphaValue() < 1.0 {
            if animate {
                // From the current alpha: an interrupted fade-out comes back smoothly.
                self.start_fade(1.0, FADE_IN_SECS, None);
            } else {
                self.stop_fade();
                self.panel.setAlphaValue(1.0);
            }
        }
    }

    fn fade_out(&mut self, generation: u64) {
        if !self.panel.isVisible() {
            return;
        }
        if reduce_motion() {
            self.stop_fade();
            self.panel.orderOut(None);
            return;
        }
        self.start_fade(0.0, FADE_OUT_SECS, Some(generation));
    }

    fn start_fade(&mut self, to: f64, seconds: f64, hides: Option<u64>) {
        self.fade = Some(Fade {
            from: self.panel.alphaValue(),
            to,
            started: Instant::now(),
            seconds,
            hides,
        });
        if self.fade_timer.is_none() {
            self.fade_timer = Some(start_fade_timer());
        }
    }

    /// One frame of the fade (ease-out).
    fn step_fade(&mut self) {
        let Some(fade) = &self.fade else {
            self.stop_fade();
            return;
        };
        let t = (fade.started.elapsed().as_secs_f64() / fade.seconds).min(1.0);
        let eased = t * (2.0 - t);
        self.panel.setAlphaValue(fade.from + (fade.to - fade.from) * eased);
        if t < 1.0 {
            return;
        }
        let hides = fade.hides;
        self.stop_fade();
        if hides.is_some_and(is_current) {
            self.panel.orderOut(None);
        }
    }

    fn stop_fade(&mut self) {
        self.fade = None;
        if let Some(timer) = self.fade_timer.take() {
            timer.invalidate();
        }
    }

    fn set_icon(&self, symbol_name: &str, tint: &NSColor) {
        self.icon.setImage(symbol(symbol_name).as_deref());
        self.icon.setContentTintColor(Some(tint));
    }

    fn set_bar(&mut self, x: f64, width: f64, percent: u8) {
        let y = HEIGHT / 2.0 - BAR_HEIGHT / 2.0;
        self.bar.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(width, BAR_HEIGHT)));
        self.bar.setHidden(false);

        // Track and colours never animate. Dynamic colours are resolved on each
        // update, under the panel's appearance, so they follow light or dark
        // (resolved outside it, the fill stayed black in dark mode).
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let origin = NSPoint::new(0.0, 0.0);
        self.track.setFrame(NSRect::new(origin, NSSize::new(width, BAR_HEIGHT)));
        let set_colors = RcBlock::new(|| {
            self.track.setBackgroundColor(Some(&NSColor::tertiaryLabelColor().CGColor()));
            self.fill.setBackgroundColor(Some(&NSColor::labelColor().CGColor()));
        });
        self.panel.effectiveAppearance().performAsCurrentDrawingAppearance(&set_colors);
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

    fn hide_bar(&mut self) {
        self.bar.setHidden(true);
        self.showing_volume = false;
    }

    /// Width of `text` on one line, in points.
    fn line_width(&self, text: &str) -> f64 {
        self.label.setStringValue(&NSString::from_str(text));
        self.label.fittingSize().width.ceil()
    }

    fn set_line(&self, text: &str, x: f64, width: f64) {
        self.label.setStringValue(&NSString::from_str(text));
        self.label.setHidden(false);
        let height = self.label.fittingSize().height;
        self.label.setFrame(NSRect::new(
            NSPoint::new(x, (HEIGHT - height) / 2.0),
            NSSize::new(width, height),
        ));
    }

    /// Lays out an error on up to three lines; returns the bubble's size.
    fn set_wrapped(&self, text: &str) -> (f64, f64) {
        let label = &self.wrapping_label;
        label.setStringValue(&NSString::from_str(text));
        label.setHidden(false);
        let max_text_width = MAX_WIDTH - CHROME_WIDTH;
        let bounds = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(max_text_width, 1000.0));
        let size = label
            .cell()
            .map(|cell| cell.cellSizeForBounds(bounds))
            .unwrap_or(NSSize::new(max_text_width, HEIGHT));
        let text_width = size.width.ceil().min(max_text_width);
        let text_height = size.height.ceil();
        let width = (CHROME_WIDTH + text_width).max(VOLUME_WIDTH);
        let height = (text_height + 2.0 * VERTICAL_PADDING).max(HEIGHT);
        label.setFrame(NSRect::new(
            NSPoint::new(TEXT_X, (height - text_height) / 2.0),
            NSSize::new(width - CHROME_WIDTH, text_height),
        ));
        (width, height)
    }
}

/// Repeating timer on the main run loop that steps the fade.
fn start_fade_timer() -> Retained<NSTimer> {
    let step = RcBlock::new(|_timer: NonNull<NSTimer>| {
        OSD.with(|cell| {
            // Skips a frame rather than panic if the OSD is being updated.
            if let Ok(mut slot) = cell.try_borrow_mut() {
                if let Some(osd) = slot.as_mut() {
                    osd.step_fade();
                }
            }
        });
    });
    // SAFETY: the timer is only added to the main run loop, so the block runs
    // on the main thread, where the OSD lives.
    let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(FADE_STEP_SECS, true, &step) };
    // Common modes: the fade goes on while the tray menu is open.
    unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
    timer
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
fn bubble_frame(width: f64, height: f64, mtm: MainThreadMarker) -> NSRect {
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
            (area.origin.x + (area.size.width - width) / 2.0).round(),
            area.origin.y + BOTTOM_MARGIN,
        ),
        NSSize::new(width, height),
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
    }
}
