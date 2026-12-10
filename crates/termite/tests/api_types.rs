//! The 0.6 growth rules: option structs are built through constructors and
//! setters, and the public lists are slices whose length is not part of
//! their type.

use std::time::Duration;

use termite::{
    AccessibilityOptions, BUILT_IN_THEMES, Backend, CalendarPresentation, FooterOptions,
    FooterPresentation, HeaderOptions, InputModes, Modifiers, ScrollOptions, SessionOptions,
    TableOptions, TableSelection, TimerOptions, TooltipOptions, Viewport, WorkerLaunch,
    WorkerOptions, contrast::Deficiency, devtools::DevtoolsOptions, document, immediate::CellStyle,
    text::ClusterClass,
};

#[test]
fn empty_constructors_match_the_defaults() {
    assert_eq!(InputModes::NONE, InputModes::default());
    assert_eq!(Modifiers::NONE, Modifiers::default());
    assert_eq!(SessionOptions::new(), SessionOptions::default());
    assert_eq!(TableOptions::new(), TableOptions::default());
    assert_eq!(TooltipOptions::new(), TooltipOptions::default());
    assert_eq!(DevtoolsOptions::new(), DevtoolsOptions::default());
    assert_eq!(HeaderOptions::new(), HeaderOptions::default());
    assert_eq!(FooterOptions::new(), FooterOptions::default());
    assert_eq!(FooterPresentation::new(), FooterPresentation::default());
    assert_eq!(CalendarPresentation::new(), CalendarPresentation::default());
    assert_eq!(ScrollOptions::new(), ScrollOptions::default());
    assert_eq!(CellStyle::new(), CellStyle::default());
    let worker = WorkerOptions::new();
    assert_eq!((worker.group, worker.exclusive), (None, false));
    let launch = WorkerLaunch::new();
    assert_eq!((launch.deferred, launch.notify), (false, false));
}

#[test]
fn setters_change_only_their_field() {
    let modifiers = Modifiers::CONTROL.with_shift(true);
    assert!(modifiers.control && modifiers.shift);
    assert!(!modifiers.alt && !modifiers.super_key && !modifiers.hyper && !modifiers.meta);
    assert_eq!(
        [Modifiers::ALT, Modifiers::SUPER, Modifiers::SHIFT],
        [
            Modifiers::NONE.with_alt(true),
            Modifiers::NONE.with_super_key(true),
            Modifiers::NONE.with_shift(true),
        ]
    );
    assert_eq!(
        Modifiers::NONE
            .with_hyper(true)
            .with_meta(true)
            .with_alt(true)
            .with_super_key(true)
            .with_hyper(false),
        Modifiers::ALT.with_super_key(true).with_meta(true)
    );

    let modes = InputModes::NONE.with_mouse(true).with_key_phases(true);
    assert!(modes.mouse && modes.key_phases && !modes.paste && !modes.focus);
    assert_eq!(
        InputModes::NONE
            .with_mouse(true)
            .with_paste(true)
            .with_focus(true)
            .with_key_phases(true),
        InputModes::ALL
    );

    let options = SessionOptions::new()
        .with_backend(Backend::Memory)
        .with_viewport(Viewport::Headless {
            columns: 20,
            rows: 4,
        })
        .with_input(modes)
        .with_scrolling_regions(true)
        .with_accessibility(AccessibilityOptions::new().with_reduced_motion(true));
    assert_eq!(options.backend, Backend::Memory);
    assert_eq!(
        options.viewport,
        Viewport::Headless {
            columns: 20,
            rows: 4
        }
    );
    assert_eq!(options.input, modes);
    assert!(options.scrolling_regions && options.accessibility.reduced_motion);

    let second = Duration::from_secs(1);
    let timer = TimerOptions::new(second)
        .with_repeat(second / 2)
        .with_ticks(3)
        .with_paused(true);
    assert_eq!(
        (timer.delay, timer.repeat, timer.ticks, timer.paused),
        (second, Some(second / 2), Some(3), true)
    );
    let worker = WorkerOptions::new().with_group(4).with_exclusive(true);
    assert_eq!((worker.group, worker.exclusive), (Some(4), true));
    let launch = WorkerLaunch::new().with_deferred(true).with_notify(true);
    assert!(launch.deferred && launch.notify);

    let table = TableOptions::new()
        .with_height(9)
        .with_pinned_rows(1)
        .with_pinned_columns(2)
        .with_header(false)
        .with_footer(true)
        .with_selection(TableSelection::Row);
    assert_eq!(
        (
            table.height,
            table.pinned_rows,
            table.pinned_columns,
            table.header,
            table.footer,
            table.selection
        ),
        (9, 1, 2, false, true, TableSelection::Row)
    );

    let tooltip = TooltipOptions::new().with_delay(second).with_max_width(12);
    assert_eq!((tooltip.delay, tooltip.max_width), (second, 12));
    let devtools = DevtoolsOptions::new()
        .with_server(false)
        .with_event_limit(8);
    assert_eq!((devtools.server, devtools.event_limit), (false, 8));
    let header = HeaderOptions::new()
        .with_tall(true)
        .with_expand_on_click(true);
    assert!(header.tall && header.expand_on_click);
    assert!(
        FooterOptions::new()
            .with_animated_scroll(true)
            .animated_scroll
    );
    let footer = FooterPresentation::new()
        .with_compact(true)
        .with_deduplicate_actions(true);
    assert!(footer.compact && footer.deduplicate_actions);
    let calendar = CalendarPresentation::new()
        .with_month_header(None)
        .with_weekday_header(None)
        .with_compact(true);
    assert!(calendar.month_header.is_none() && calendar.weekday_header.is_none());
    assert!(calendar.compact && calendar.surrounding.is_none());
    assert!(ScrollOptions::new().with_force(true).force);
}

#[test]
fn public_lists_are_slices() {
    // Naming the element type without a length keeps a new entry additive.
    let backends: &[Backend] = Backend::ALL;
    let themes: &[&str] = BUILT_IN_THEMES;
    let deficiencies: &[Deficiency] = Deficiency::ALL;
    let classes: &[ClusterClass] = ClusterClass::UNCERTAIN;
    let legacy: &[&str] = document::LEGACY_FEATURES;
    let named: &[(&str, u16)] = document::NAMED_FEATURES;
    assert_eq!(backends.first(), Some(&Backend::Memory));
    assert_eq!(themes[..2], ["dark", "light"]);
    assert_eq!(deficiencies.len(), 3);
    assert!(!classes.contains(&ClusterClass::Other));
    assert_eq!(legacy.len(), 63);
    assert!(named.iter().all(|&(_, minor)| minor > 63));
}
