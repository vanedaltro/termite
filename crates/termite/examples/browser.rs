use std::{
    io::{self, Write},
    time::Duration,
};

use termite::{
    AttributedRichText, BindingScope, Breakpoints, Chart, ChartAlignment, ChartAxis, ChartDataset,
    ChartDatasetKind, ChartInteraction, ChartLegend, ChartLegendLimit, ChartLegendPosition,
    ChartPoint, ChartPresentation, ChartRange, ChartSeries, Choice, ChoiceItem, ChoiceKind,
    ClockFormat, Color, DrawingShape, DrawingStep, EditEvent, EditMode, Editor, Event,
    FieldInputType, FieldRestriction, FooterGroup, FooterOptions, FooterPresentation, GradientStop,
    HeaderAction, HeaderClock, HeaderOptions, InteractionInput, KeyBinding, KeySymbol, Keymap,
    LoadingCover, MarkerBatch, MarkerMode, MarkerShape, Modifiers, Node, Notification,
    NotificationSeverity, Pane, Point, PointerButton, PointerKind, ProgressBar, RichText,
    RuntimeEvent, ScrollMotion, ScrollOptions, SelectPresentation, SeriesKind, Session, Shortcut,
    Size, Split, SplitLength, SplitPane, SystemCommands, TabStrip, TabTrack, TextSpan, TextStyle,
    TextTarget, Theme, TooltipOptions, Tree, TreeChildren, TreeEntry, Widget, WidgetOutcome,
    browser::BrowserHost,
};
use termite::{
    ChartAnnotation, ChartAxisSide, ChartLineStyle, ChartNumberFormat, ChartScale, ChartTickFormat,
    ChartTicks, ListItem, StructuredList,
};
// Candlestick, box plot and pie charts (ABI 1.135).
use termite::{Candle, PieChart, PieLegendPosition, PieSlice};

/// Automatic tooltips over a button whose hits remain reachable beneath the surface.
fn tooltips() -> Result<Session, Box<dyn std::error::Error>> {
    let mut session = Session::headless(Size::new(40, 8), Theme::default())?;
    session.set_tooltip_options(TooltipOptions {
        delay: Duration::from_millis(200),
        ..TooltipOptions::default()
    })?;
    session.submit(Node::column(
        1,
        vec![
            Node::label(2, "Hover for help").with_tooltip(AttributedRichText::from_markup(
                "[bold]Styled[/] hint over the button",
            )?),
            Node::button(3, "Action", 42),
        ],
    ))?;
    session.set_stylesheet("Tooltip { background: #102030; color: #e0e0ff; }")?;
    Ok(session)
}

/// A field, a button and a soft-wrapped document for the browser input-method
/// checks: the page's textarea follows the field caret and its composition
/// events arrive as `compose` inputs.
fn composition() -> Result<Session, Box<dyn std::error::Error>> {
    let mut session = Session::headless(Size::new(20, 5), Theme::default())?;
    let mut document = Editor::new(EditMode::Document, "");
    document.soft_wrap = true;
    session.submit(Node::column(
        1,
        vec![
            Node::widget(2, Widget::editor(Editor::new(EditMode::Field, "ab"), 1)),
            Node::button(3, "Go", 42),
            Node::widget(4, Widget::editor(document, 2)),
        ],
    ))?;
    session.focus(2)?;
    Ok(session)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session;
    let clipboard = std::env::args().any(|argument| argument == "--clipboard");
    let fuzzy = std::env::args().any(|argument| argument == "--command-fuzzy");
    let screen_selection = std::env::args().any(|argument| argument == "--screen-selection");
    let screen_overlays = std::env::args().any(|argument| argument == "--screen-overlays");
    let structured = std::env::args().any(|argument| argument == "--structured-list");
    let devtools = std::env::args().any(|argument| argument == "--devtools");
    let split_panes = std::env::args().any(|argument| argument == "--split-panes");
    let chart_interaction = std::env::args().any(|argument| argument == "--chart-interaction");
    let accessibility = std::env::args().any(|argument| argument == "--accessibility");
    if std::env::args().any(|argument| argument == "--composition") {
        session = composition()?;
    } else if std::env::args().any(|argument| argument == "--tooltips") {
        session = tooltips()?;
    } else if clipboard {
        session = Session::headless(Size::new(60, 16), Theme::default())?;
        configure_clipboard(&mut session)?;
    } else if screen_selection {
        session = Session::headless(Size::new(16, 6), Theme::default())?;
        configure_screen_selection(&mut session)?;
    } else if screen_overlays {
        session = Session::headless(Size::new(60, 16), Theme::default())?;
        configure_screen_overlay(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--syntax") {
        session = Session::headless(Size::new(24, 4), Theme::default())?;
        configure_syntax(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--tab-track") {
        session = Session::headless(Size::new(16, 4), Theme::default())?;
        configure_tab_track(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--chart-presentation") {
        session = Session::headless(Size::new(26, 8), Theme::default())?;
        session.set_stylesheet("#plot { border: solid; }")?;
        session.submit(chart_presentation(true))?;
    } else if std::env::args().any(|argument| argument == "--plots") {
        session = Session::headless(Size::new(24, 9), Theme::default())?;
        session.submit(plots())?;
    } else if std::env::args().any(|argument| argument == "--live-series") {
        session = Session::headless(Size::new(24, 12), Theme::default())?;
        session.set_stylesheet("#ticks { glyph-color: #00ff00; }")?;
        session.submit(live_series())?;
    } else if std::env::args().any(|argument| argument == "--chart-axes") {
        session = Session::headless(Size::new(30, 10), Theme::default())?;
        session.set_stylesheet(
            ".chart { chart-threshold-color: #ff0000; chart-band-background: #000080; }",
        )?;
        session.submit(chart_axes())?;
    } else if std::env::args().any(|argument| argument == "--summary-charts") {
        session = Session::headless(Size::new(12, 10), Theme::default())?;
        session.submit(summary_charts())?;
    } else if std::env::args().any(|argument| argument == "--loading-cover") {
        session = Session::headless(Size::new(16, 8), Theme::default())?;
        configure_loading_cover(&mut session)?;
    } else if structured {
        session = Session::headless(Size::new(20, 7), Theme::default())?;
        configure_structured_list(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--scroll-motion") {
        session = Session::headless(Size::new(16, 8), Theme::default())?;
        configure_scroll_motion(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--scroll-anchor") {
        session = Session::headless(Size::new(16, 6), Theme::default())?;
        configure_scroll_anchor(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--maximize") {
        session = Session::headless(Size::new(60, 16), Theme::default())?;
        configure_maximize(&mut session)?;
    } else if split_panes {
        session = Session::headless(Size::new(24, 6), Theme::default())?;
        configure_split_panes(&mut session)?;
    } else if chart_interaction {
        session = Session::headless(Size::new(21, 8), Theme::default())?;
        configure_chart_interaction(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--keymaps") {
        session = Session::headless(Size::new(30, 4), Theme::default())?;
        configure_keymaps(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--widget-parts") {
        session = Session::headless(Size::new(24, 8), Theme::default())?;
        configure_widget_parts(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--images") {
        session = Session::headless(Size::new(20, 6), Theme::default())?;
        session.set_stylesheet("#art { height: 1fr; }")?;
        session.submit(image_scene(false))?;
        session.focus(2)?;
    } else if std::env::args().any(|argument| argument == "--breakpoints") {
        session = Session::headless(Size::new(30, 4), Theme::default())?;
        configure_breakpoints(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--header-clock") {
        session = Session::headless(Size::new(40, 4), Theme::default())?;
        configure_header_clock(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--component-notifications") {
        session = Session::headless(Size::new(24, 4), Theme::default())?;
        configure_component_notifications(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--deferred-mount") {
        session = Session::headless(Size::new(30, 6), Theme::default())?;
        configure_deferred_mount(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--system-commands") {
        session = Session::headless(Size::new(40, 8), Theme::default())?;
        configure_system_commands(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--item-grid") {
        session = Session::headless(Size::new(26, 8), Theme::default())?;
        configure_item_grid(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--editor-decorations") {
        session = Session::headless(Size::new(20, 4), Theme::default())?;
        configure_editor_decorations(&mut session)?;
    } else if devtools {
        session = Session::headless(Size::new(30, 6), Theme::default())?;
        configure_devtools(&mut session)?;
    } else if accessibility {
        session = Session::headless(Size::new(48, 14), Theme::default())?;
        configure_accessibility(&mut session)?;
    } else if std::env::args().any(|argument| argument == "--notifications") {
        session = Session::headless(Size::new(60, 16), Theme::default())?;
        configure_notifications(&mut session)?;
    } else if fuzzy {
        session = Session::headless(Size::new(24, 6), Theme::default())?;
        session.set_command_providers(vec!["app".into(), "system".into()])?;
        session.submit(command_fuzzy_rows(&[]))?;
        session.focus(FUZZY_FIELD)?;
    } else {
        session = Session::headless(Size::new(60, 16), Theme::default())?;
        configure_workspace(&mut session)?;
    }
    let host = BrowserHost::bind()?;
    println!("{}", host.url());
    if devtools {
        // The inspector serves its own page; the browser host answers its requests.
        let status = session.start_devtools(termite::DevtoolsOptions::default())?;
        println!("{}", status.url.expect("devtools server URL"));
    }
    io::stdout().flush()?;
    let mut legend = true;
    let mut live_ticks = 0u32;
    let mut image_covered = false;
    let mut anchored_rows = ANCHORED_ROWS;
    let exit = host.serve(session, |session, routed| {
        if clipboard {
            return clipboard_effects(session, routed);
        }
        if screen_selection {
            // Report the selection after each input; Ctrl+C copies it itself.
            eprintln!(
                "Selection({:?}, outcome={:?}, clipboard={:?})",
                session.text_selection()?.map(|selection| selection.text),
                routed.outcome,
                session.clipboard()?
            );
            return Ok(());
        }
        if fuzzy {
            return command_fuzzy(session, routed);
        }
        if accessibility {
            return accessibility_effects(session, routed);
        }
        if let Event::Action(action) = routed.outcome {
            eprintln!("Action({action})");
            match (action, session.focused_key()) {
                (MAXIMIZE_ACTION, Some(key)) => {
                    session.maximize_container(key)?;
                }
                (REMAP_ACTION, _) => {
                    session.set_keymap(Keymap::new().with_entry("ring", [function_key(2)]))?;
                }
                (RESTORE_ACTION, _) => {
                    session.restore_maximized()?;
                }
                (APPEND_ACTION, _) => {
                    anchored_rows += 1;
                    session.submit(anchored_feed(anchored_rows))?;
                    let state = session.scroll_state(ANCHORED_FEED)?;
                    eprintln!(
                        "Anchor(rows={anchored_rows}, y={}, max_y={}, {:?})",
                        state.y,
                        state.max_y,
                        session.scroll_anchor(ANCHORED_FEED)?
                    );
                }
                (IMAGE_COVER_ACTION, _) => {
                    image_covered = !image_covered;
                    session.submit(image_scene(image_covered))?;
                }
                (LIVE_TICK_ACTION, _) => {
                    // One appended point and a new headline, never a resubmitted scene.
                    live_ticks += 1;
                    let value = f64::from(live_ticks % 4);
                    session.append_chart_points(
                        LIVE_CHART,
                        "load",
                        &[(f64::from(live_ticks), value)],
                    )?;
                    session.set_big_text(LIVE_TICKS, live_ticks.to_string())?;
                }
                (LEGEND_ACTION, _) => {
                    legend = !legend;
                    session.submit(chart_presentation(legend))?;
                }
                (NOTIFY_ACTION, _) => {
                    session.notify(
                        Notification::new(RichText::new(vec![
                            TextSpan::plain("ok").targeted(TextTarget::Action(7)),
                        ]))
                        .with_title("Hi")
                        .with_severity(NotificationSeverity::Warning)
                        .with_timeout(Duration::from_secs(60)),
                    )?;
                }
                (KEYS_ACTION, _) => {
                    // A host palette selection of the Keys system command.
                    session.begin_command_query("keys")?;
                    let invocation =
                        session.run_command(termite::SYSTEM_COMMAND_PROVIDER, "keys")?;
                    eprintln!("SystemCommand({invocation:?})");
                }
                (TOGGLE_LOADING_ACTION, _) => {
                    let cover = (!session.loading(2)?).then_some(LoadingCover::Indicator);
                    session.set_loading(2, cover)?;
                }
                (BRIEF_ACTION, _) => {
                    session.notify(
                        Notification::new(RichText::plain("brief"))
                            .with_timeout(Duration::from_millis(400)),
                    )?;
                }
                _ => {}
            }
        }
        while (split_panes || chart_interaction)
            && let Some(event) = session.poll_widget()?
        {
            eprintln!("Widget(key={}, {:?})", event.key, event.outcome);
        }
        while structured && let Some(event) = session.poll_widget()? {
            eprintln!("Widget(key={}, {:?})", event.key, event.outcome);
        }
        while let Some(event) = session.poll_runtime()? {
            if let RuntimeEvent::ScrollComplete { owner, action } = event {
                eprintln!("ScrollComplete(owner={}, action={action})", owner.key);
            }
        }
        while let Some(click) = session.poll_notification()? {
            eprintln!(
                "NotificationClick(id={}, target={:?})",
                click.id, click.target
            );
        }
        while let Some(notification) = session.poll_component_notification()? {
            eprintln!(
                "ComponentNotification({})",
                serde_json::to_string(&notification).expect("notification JSON")
            );
        }
        while screen_overlays && let Some(event) = session.poll_widget()? {
            if let WidgetOutcome::Edit {
                event: EditEvent::Restricted,
            } = event.outcome
            {
                eprintln!("Restricted(key={})", event.key);
            }
            eprintln!("Widget(key={}, {:?})", event.key, event.outcome);
        }
        while let Some(click) = session.poll_click()? {
            eprintln!(
                "Click(key={}, button={:?}, count={})",
                click.component.key, click.button, click.count
            );
        }
        // Copy a finished text selection, as an application's copy command would.
        if let InteractionInput::Pointer {
            pointer: PointerKind::Up(PointerButton::Left),
            ..
        } = routed.input
            && let Some(text) = session.copy_text_selection()?
        {
            eprintln!("Copied({text:?})");
        }
        Ok(())
    })?;
    eprintln!("{exit:?}");
    Ok(())
}

const A11Y_MOTION: u64 = 11;
const A11Y_SAVE_ACTION: u64 = 90;

/// A settings screen for the accessibility mirror: a banner, a separator,
/// tabs, a checkbox, a select, a button that shows a notification and
/// blinking text.
fn configure_accessibility(session: &mut Session) -> Result<(), Box<dyn std::error::Error>> {
    let items = |labels: &[&str]| -> Vec<ChoiceItem> {
        labels
            .iter()
            .enumerate()
            .map(|(index, label)| ChoiceItem::new(index as u64 + 1, *label))
            .collect()
    };
    session.set_title("Settings")?;
    session.submit(Node::column(
        1,
        vec![
            Node::chrome(2, termite::Chrome::Header),
            Node::chrome(3, termite::Chrome::Separator),
            Node::panes(
                4,
                termite::PaneMode::Tabs,
                vec![
                    Pane {
                        label: "General".into(),
                        node: Node::column(
                            10,
                            vec![
                                Node::widget(
                                    A11Y_MOTION,
                                    Widget::Choice(Choice::new(
                                        ChoiceKind::Checkbox,
                                        items(&["Reduce motion"]),
                                        1,
                                    )),
                                ),
                                Node::widget(
                                    12,
                                    Widget::Choice(
                                        Choice::new(
                                            ChoiceKind::Select,
                                            items(&["Dark", "Light", "High contrast"]),
                                            3,
                                        )
                                        .with_prompt("Theme"),
                                    ),
                                ),
                                Node::button(13, "Save", A11Y_SAVE_ACTION),
                                Node::attributed_text(
                                    14,
                                    AttributedRichText::from_markup("[blink]Unsaved changes[/]")?,
                                ),
                            ],
                        ),
                    },
                    Pane {
                        label: "About".into(),
                        node: Node::label(20, "Termite settings demo"),
                    },
                ],
                Some(10),
            ),
        ],
    ))?;
    session.focus(A11Y_MOTION)?;
    Ok(())
}

/// Save shows a notification; the checkbox switches reduced motion.
fn accessibility_effects(
    session: &mut Session,
    routed: &termite::RoutedInput,
) -> Result<(), termite::Error> {
    if routed.outcome == Event::Action(A11Y_SAVE_ACTION) {
        eprintln!("Action({A11Y_SAVE_ACTION})");
        session.notify(
            Notification::new(RichText::plain("Settings stored"))
                .with_title("Saved")
                .with_timeout(Duration::from_secs(30)),
        )?;
    }
    while let Some(event) = session.poll_widget()? {
        if let (A11Y_MOTION, WidgetOutcome::Chosen { selected, .. }) = (event.key, event.outcome) {
            session.set_reduced_motion(!selected.is_empty())?;
            eprintln!("ReducedMotion({})", !selected.is_empty());
        }
    }
    let preferences = session.host_preferences();
    eprintln!(
        "Preferences(reduced_motion={}, contrast={:?}, forced_colors={})",
        preferences.reduced_motion, preferences.contrast, preferences.forced_colors
    );
    Ok(())
}

const LEGEND_ACTION: u64 = 81;
const LIVE_TICK_ACTION: u64 = 82;
const LIVE_TICKS: u64 = 4;
const LIVE_CHART: u64 = 5;

/// A tick button that appends one point to a following chart and updates a
/// big-digit counter.
fn live_series() -> Node {
    let chart = ChartPresentation::new(
        6,
        ChartAxis::new(0.0, 8.0),
        ChartAxis::new(0.0, 3.0).with_ticks([RichText::plain("0"), RichText::plain("3")]),
    )
    .without_legend()
    .with_live(
        termite::ChartLive::default()
            .with_capacity(32)
            .following()
            .with_time_labels(termite::ChartTimeLabels::Elapsed, 2),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, [(0.0, 0.0)])
            .with_name(RichText::plain("load"))
            .with_marker(MarkerMode::Custom('*')),
    );
    Node::column(
        1,
        vec![
            Node::button(2, "Tick", LIVE_TICK_ACTION),
            Node::big_text(LIVE_TICKS, termite::BigText::new("0")).identified("ticks"),
            Node::chart_presentation(LIVE_CHART, chart),
        ],
    )
}

/// A bordered chart presentation whose button toggles the overlay legend.
fn chart_presentation(legend: bool) -> Node {
    let style = |index| TextStyle {
        foreground: Some(Color::Indexed(index)),
        ..TextStyle::default()
    };
    let high = RichText::new(vec![TextSpan::plain("高").styled(style(5))]);
    let chart = ChartPresentation::new(
        7,
        ChartAxis::new(0.0, 1.0)
            .with_ticks([RichText::plain("0"), RichText::plain("1")])
            .with_style(style(3)),
        ChartAxis::new(0.0, 1.0)
            .with_ticks([RichText::plain("lo"), high])
            .with_alignment(ChartAlignment::End),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Area, [(0.0, 0.25), (1.0, 0.75)])
            .with_name(RichText::plain("cpu"))
            .with_marker(MarkerMode::Braille)
            .with_style(style(7)),
    )
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Line, [(-1.0, 0.5), (2.0, 0.5)])
            .with_marker(MarkerMode::Custom('*'))
            .with_style(style(6)),
    );
    let chart = if legend {
        chart.with_legend(
            ChartLegend::new(ChartLegendPosition::Top)
                .with_width(ChartLegendLimit::Uncapped)
                .with_height(ChartLegendLimit::Uncapped),
        )
    } else {
        chart.without_legend()
    };
    Node::column(
        1,
        vec![
            Node::button(3, "Legend", LEGEND_ACTION),
            Node::chart_presentation(2, chart)
                .identified("plot")
                .with_border_title(RichText::plain("Load")),
        ],
    )
}

/// A stacked bar chart over a heatmap (ABI 1.131).
fn plots() -> Node {
    let style = |index| TextStyle {
        foreground: Some(Color::Indexed(index)),
        ..TextStyle::default()
    };
    let bars = termite::BarChart::new(6)
        .with_categories(["read", "write"])
        .with_series(
            termite::BarSeries::new([3.0, 1.5])
                .with_name("ok")
                .with_style(style(2)),
        )
        .with_series(
            termite::BarSeries::new([1.0, 2.0])
                .with_name("err")
                .with_style(style(1)),
        )
        .with_layout(termite::BarLayout::Stacked);
    let heatmap = termite::Heatmap::new([[Some(0.0), Some(4.0)], [Some(8.0), None]])
        .with_row_labels(["a", "b"])
        .with_legend(false);
    Node::column(1, vec![Node::bar_chart(2, bars), Node::heatmap(3, heatmap)])
}

/// Value ticks, a threshold, a band and a logarithmic second Y axis.
fn chart_axes() -> Node {
    let format = ChartTickFormat::new;
    let chart = ChartPresentation::new(
        10,
        ChartAxis::new(0.0, 10.0).with_value_ticks(ChartTicks::default()),
        ChartAxis::new(0.0, 1.0)
            .with_value_ticks(ChartTicks::new(format(ChartNumberFormat::Percent))),
    )
    .with_y2(
        ChartAxis::new(1.0, 1000.0)
            .with_scale(ChartScale::Log10)
            .with_value_ticks(ChartTicks::new(format(ChartNumberFormat::Si))),
    )
    .without_legend()
    .with_annotation(
        ChartAnnotation::horizontal_line(0.75)
            .with_label(RichText::plain("SLO"))
            .with_line(ChartLineStyle::Dashed),
    )
    .with_annotation(ChartAnnotation::horizontal_band(0.0, 0.25))
    .with_dataset(ChartDataset::new(
        ChartDatasetKind::Line,
        [(0.0, 0.1), (10.0, 0.9)],
    ))
    .with_dataset(
        ChartDataset::new(ChartDatasetKind::Scatter, [(5.0, 100.0)])
            .with_axis(ChartAxisSide::Right),
    );
    Node::chart_presentation(1, chart).class("chart")
}

/// Candlesticks above a half-block pie, which both reproject on resize.
fn summary_charts() -> Node {
    let candles = ChartPresentation::new(6, ChartAxis::new(0.0, 2.0), ChartAxis::new(0.0, 5.0))
        .without_legend()
        .with_dataset(ChartDataset::candlestick([
            Candle::new(0.0, 1.0, 4.0, 0.0, 3.0),
            Candle::new(1.0, 4.0, 5.0, 1.0, 2.0),
            Candle::new(2.0, 2.0, 4.0, 0.0, 2.0),
        ]));
    let pie = PieChart::new(4, [PieSlice::new("A", 1.0), PieSlice::new("B", 1.0)])
        .with_marker(MarkerMode::HalfBlock)
        .with_legend(PieLegendPosition::Hidden);
    Node::column(
        1,
        vec![
            Node::chart_presentation(2, candles),
            Node::pie_chart(3, pie),
        ],
    )
}

/// A list whose items own styled, wrapping, disabled and interactive children.
fn configure_structured_list(session: &mut Session) -> Result<(), Box<dyn std::error::Error>> {
    let list = StructuredList::new(
        vec![
            ListItem::new(
                1,
                vec![
                    Node::attributed_text(
                        11,
                        AttributedRichText::from_markup("[bold][fg=#e05050]Alpha[/][/]")?,
                    ),
                    Node::rich_text(12, RichText::plain("first detail text")),
                ],
            ),
            ListItem::new(2, vec![Node::label(21, "Beta off")]).disabled(),
            ListItem::new(
                3,
                vec![Node::label(31, "Gamma"), Node::button(32, "Go", 77)],
            ),
            ListItem::label(4, "Delta"),
            ListItem::label(5, "Epsilon"),
        ],
        4,
    );
    session.submit(Node::column(
        100,
        vec![Node::structured_list(10, list), Node::label(9, "Below")],
    ))?;
    Ok(())
}

const COPY_ACTION: u64 = 74;
const BELL_ACTION: u64 = 75;
const LOCAL_COPY_ACTION: u64 = 76;

fn configure_clipboard(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::column(
        1,
        vec![
            Node::widget(2, Widget::editor(Editor::new(EditMode::Field, ""), 1)),
            Node::button(3, "Copy", COPY_ACTION),
        ],
    ))?;
    session.focus(2)?;
    session.set_clipboard_export(true)?;
    for (function, label, action) in [
        (7, "Copy", COPY_ACTION),
        (8, "Bell", BELL_ACTION),
        (9, "Local", LOCAL_COPY_ACTION),
    ] {
        session.bind_key(
            BindingScope::Global,
            KeyBinding {
                shortcut: Shortcut {
                    key: KeySymbol::Function(function),
                    modifiers: Modifiers::default(),
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    Ok(())
}

const FUZZY_FIELD: u64 = 2;

/// The search field followed by one row per ranked match, with matched characters in bold.
fn command_fuzzy_rows(matches: &[termite::CommandMatch]) -> Node {
    let mut rows = vec![Node::widget(
        FUZZY_FIELD,
        Widget::editor(Editor::new(EditMode::Field, ""), 1),
    )];
    for (index, row) in matches.iter().enumerate() {
        let offsets = row.offsets.as_deref().unwrap_or_default();
        let spans = row
            .entry
            .label
            .chars()
            .enumerate()
            .map(|(offset, character)| {
                TextSpan::plain(character).styled(TextStyle {
                    bold: Some(offsets.contains(&offset)),
                    ..TextStyle::default()
                })
            })
            .collect();
        rows.push(Node::rich_text(10 + index as u64, RichText::new(spans)));
    }
    Node::column(1, rows)
}

/// Rank both providers' commands against the field text after each edit.
fn command_fuzzy(
    session: &mut Session,
    routed: &termite::RoutedInput,
) -> Result<(), termite::Error> {
    if routed.target != Some(FUZZY_FIELD) || routed.outcome != Event::Updated {
        return Ok(());
    }
    let text = session.widget_value(FUZZY_FIELD)?.value().to_owned();
    let query = session.begin_command_query_with(text, termite::CommandMatchMode::Fuzzy)?;
    let entry = |id: &str, label: &str, action| termite::CommandEntry {
        id: id.into(),
        label: label.into(),
        description: String::new(),
        available: true,
        action,
    };
    session.publish_commands(
        query.ticket,
        "system",
        vec![entry("start", "Quick start", 3), entry("theme", "Theme", 4)],
    )?;
    session.publish_commands(
        query.ticket,
        "app",
        vec![
            entry("shot", "Screenshot", 5),
            entry("quit", "Quit", 1),
            entry("quiet", "Toggle quiet mode", 2),
        ],
    )?;
    let matches = session.command_matches()?;
    eprintln!(
        "Ranked({:?}, {})",
        query.text,
        matches
            .iter()
            .map(|row| format!(
                "{}{:?}",
                row.entry.id,
                row.offsets.as_deref().unwrap_or_default()
            ))
            .collect::<Vec<_>>()
            .join(" ")
    );
    session.submit(command_fuzzy_rows(&matches))
}

/// Selectable labels in two containers with screen selection and clipboard export.
fn configure_screen_selection(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::column(
        1,
        vec![
            Node::column(
                10,
                vec![
                    Node::label(2, "hello world").with_text_selection(true),
                    Node::label(3, "plain"),
                    Node::label(4, "second line").with_text_selection(true),
                ],
            ),
            Node::column(
                20,
                vec![Node::label(5, "outside").with_text_selection(true)],
            ),
        ],
    ))?;
    session.set_screen_selection(true)?;
    session.set_clipboard_export(true)
}

fn clipboard_effects(
    session: &mut Session,
    routed: &termite::RoutedInput,
) -> Result<(), termite::Error> {
    let effect = match routed.outcome {
        // A resize is not a user gesture, so the browser cannot write the clipboard.
        Event::Resized(_) => session.copy_to_clipboard("resized")?,
        Event::Action(COPY_ACTION) => session.copy_to_clipboard("Grüße 界\n\u{7}")?,
        Event::Action(BELL_ACTION) => session.bell()?,
        Event::Action(LOCAL_COPY_ACTION) => {
            session.set_clipboard_export(false)?;
            let effect = session.copy_to_clipboard("local")?;
            session.set_clipboard_export(true)?;
            effect
        }
        _ => return Ok(()),
    };
    eprintln!(
        "Effect({:?}, {effect:?}, clipboard={:?})",
        routed.outcome,
        session.clipboard()?
    );
    Ok(())
}

const QUIT_ACTION: u64 = 77;
const KEYS_ACTION: u64 = 78;

/// A quit binding that the interrupt hint names and a key that runs the
/// Keys system command, as a host palette selection would.
fn configure_system_commands(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::column(
        1,
        vec![
            Node::button(3, "Edit", 30).with_help("**Edit** guide"),
            Node::button(4, "View", 40),
        ],
    ))?;
    for (key, control, label, action) in [
        (KeySymbol::Character('q'), true, "Quit", QUIT_ACTION),
        (KeySymbol::Function(2), false, "Keys", KEYS_ACTION),
    ] {
        session.bind_key(
            BindingScope::Screen,
            KeyBinding {
                shortcut: Shortcut {
                    key,
                    modifiers: Modifiers {
                        control,
                        ..Modifiers::default()
                    },
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    session.set_system_commands(
        SystemCommands::new()
            .with_provider()
            .with_quit_action(QUIT_ACTION),
    )
}

const NOTIFY_ACTION: u64 = 72;
const BRIEF_ACTION: u64 = 73;

fn configure_notifications(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::column(
        1,
        (0..8)
            .map(|index| {
                Node::button(
                    10 + index,
                    format!("Button {index} {}", ".".repeat(20)),
                    100 + index,
                )
            })
            .collect(),
    ))?;
    session.focus(10)?;
    for (function, label, action) in [(5, "Toast", NOTIFY_ACTION), (6, "Brief", BRIEF_ACTION)] {
        session.bind_key(
            BindingScope::Global,
            KeyBinding {
                shortcut: Shortcut {
                    key: KeySymbol::Function(function),
                    modifiers: Modifiers::default(),
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    Ok(())
}

const REMAP_ACTION: u64 = 95;
const RING_ACTION: u64 = 96;

fn function_key(number: u8) -> Shortcut {
    Shortcut {
        key: KeySymbol::Function(number),
        modifiers: Modifiers::default(),
    }
}

/// A document editor with line, bracket and hover parts above a multi-select
/// list with an explicit separator row.
fn configure_widget_parts(session: &mut Session) -> Result<(), termite::Error> {
    session.set_stylesheet(
        "#doc { cursor-line-background: #008000; bracket-match-color: #0000ff; } \
         #doc:hover { cursor-line-background: #800000; } \
         #opts { option-separator-color: #ff0000; indicator-selected-color: #00ff00; }",
    )?;
    session.submit(Node::column(
        1,
        vec![
            Node::widget(
                2,
                Widget::editor(Editor::new(EditMode::Document, "f(a)\nb"), 2),
            )
            .identified("doc"),
            Node::widget(
                3,
                Widget::Choice(Choice::new(
                    ChoiceKind::MultiSelect,
                    vec![
                        ChoiceItem::new(31, "A"),
                        ChoiceItem::separator(32),
                        ChoiceItem::new(33, "B"),
                    ],
                    3,
                )),
            )
            .identified("opts"),
        ],
    ))?;
    session.focus(2)
}

/// An interactive chart above a button: hover shows the crosshair and
/// tooltip, the wheel zooms and a drag pans.
fn configure_chart_interaction(session: &mut Session) -> Result<(), termite::Error> {
    session.set_stylesheet("Chart { chart-cursor-color: #ff0000; }")?;
    let chart = ChartPresentation::new(
        7,
        ChartAxis::new(0.0, 8.0).with_ticks([RichText::plain("0"), RichText::plain("8")]),
        ChartAxis::new(0.0, 4.0).with_ticks([RichText::plain("0"), RichText::plain("4")]),
    )
    .without_legend()
    .with_dataset(
        ChartDataset::new(
            ChartDatasetKind::Line,
            [(0.0, 0.0), (2.0, 2.0), (4.0, 4.0), (6.0, 2.0), (8.0, 0.0)],
        )
        .with_name(RichText::plain("a")),
    )
    .with_dataset(
        ChartDataset::new(
            ChartDatasetKind::Scatter,
            [(1.0, 3.0), (5.0, 1.0), (7.0, 3.0)],
        )
        .with_name(RichText::plain("b")),
    );
    session.submit(Node::column(
        1,
        vec![
            Node::interactive_chart(2, chart, ChartInteraction::default()),
            Node::button(3, "Other", 5),
        ],
    ))?;
    // Keep keyboard focus on the button so only hovering shows the crosshair.
    session.draw()?;
    session.focus(3)
}

/// An identified F1 binding that the F3 binding moves to F2 through a keymap.
/// A collapsible left pane beside a right pane, with styled divider states.
fn configure_split_panes(session: &mut Session) -> Result<(), termite::Error> {
    session.set_stylesheet(
        "Split { splitter-divider-color: #00ff00; splitter-divider-hover-color: #0000ff; \
         splitter-divider-active-color: #ff0000; }",
    )?;
    session.submit(Node::split(
        1,
        Split::horizontal(vec![
            SplitPane::new(Node::label(2, "Left"))
                .with_size(SplitLength::Cells(9))
                .collapsible(true),
            SplitPane::new(Node::button(3, "Right", 5)),
        ]),
    ))?;
    // Keep keyboard focus on the button so the divider shows its idle paint.
    session.draw()?;
    session.focus(3)
}

fn configure_keymaps(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::column(
        1,
        vec![
            Node::button(2, "Read", 2),
            Node::footer(3, FooterOptions::default()),
        ],
    ))?;
    session.bind_key(
        BindingScope::Global,
        KeyBinding::new(function_key(1), RING_ACTION, "Ring").with_id("ring"),
    )?;
    session.bind_key(
        BindingScope::Global,
        KeyBinding::new(function_key(3), REMAP_ACTION, "Remap"),
    )
}

/// A row whose side label and main padding follow the screen's breakpoint classes.
const IMAGE_COVER_ACTION: u64 = 99;

/// An image under a button; the button toggles a label covering one image cell.
fn image_scene(covered: bool) -> Node {
    let image = termite::Image::decode(include_bytes!("../tests/images/quadrants.png"))
        .expect("bundled PNG");
    let overlays = if covered {
        vec![termite::Layer {
            x: 1,
            y: 1,
            size: Size::new(2, 1),
            node: Node::label(5, "!!"),
        }]
    } else {
        Vec::new()
    };
    Node::column(
        1,
        vec![
            Node::button(2, "Cover", IMAGE_COVER_ACTION),
            Node::layers(
                3,
                Node::image(4, termite::ImageView::new(image).with_alt("Quadrants")),
                overlays,
            )
            .identified("art"),
        ],
    )
}

fn configure_breakpoints(session: &mut Session) -> Result<(), termite::Error> {
    session.set_stylesheet(
        "#side { width: 8; } .-narrow #side { display: none; } .-tall #main { padding-top: 1; }",
    )?;
    session.set_breakpoints(
        Breakpoints::default()
            .with_horizontal([(0, "-narrow"), (24, "-wide")])
            .with_vertical([(0, "-short"), (6, "-tall")]),
    )?;
    session.submit(Node::row(
        1,
        vec![
            Node::label(2, "Side").identified("side"),
            Node::label(3, "Main").identified("main"),
        ],
    ))
}

const MAXIMIZE_ACTION: u64 = 70;
const RESTORE_ACTION: u64 = 71;
const SCROLL_DONE_ACTION: u64 = 91;

const TOGGLE_LOADING_ACTION: u64 = 97;

/// A focused field behind a loading cover, an outside toggle and a standalone indicator.
fn configure_loading_cover(session: &mut Session) -> Result<(), termite::Error> {
    session.set_stylesheet("#box { height: 4; }")?;
    session.submit(Node::column(
        1,
        vec![
            Node::column(
                2,
                vec![
                    Node::widget(4, Widget::editor(Editor::new(EditMode::Field, "abc"), 1)),
                    Node::label(5, "row2"),
                ],
            )
            .identified("box"),
            Node::button(9, "Toggle", TOGGLE_LOADING_ACTION),
            Node::loading_indicator(10),
        ],
    ))?;
    session.focus(4)?;
    session.set_loading(2, Some(LoadingCover::Indicator))?;
    Ok(())
}

/// A slow, timed scroll that starts with the session clock on connection.
fn configure_scroll_motion(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::scroll(
        60,
        Size::new(16, 30),
        0,
        0,
        Node::column(
            61,
            (0..30)
                .map(|row| Node::label(100 + row, format!("M{row:02}")))
                .collect(),
        ),
    ))?;
    // Two rows over six seconds keep the intermediate offset for three seconds.
    let motion = ScrollMotion::duration(Duration::from_secs(6)).with_action(SCROLL_DONE_ACTION);
    session.scroll_to_with(
        60,
        None,
        Some(2),
        ScrollOptions::default().with_motion(motion),
    )
}

const ANCHORED_FEED: u64 = 71;
const ANCHORED_ROWS: u64 = 8;
const APPEND_ACTION: u64 = 98;

/// A five-row feed anchored to its end above a button that appends one row.
fn anchored_feed(rows: u64) -> Node {
    Node::column(
        70,
        vec![
            Node::column(
                ANCHORED_FEED,
                (1..=rows)
                    .map(|row| Node::label(100 + row, format!("A{row:02}")))
                    .collect(),
            )
            .identified("anchored"),
            Node::button(79, "Add", APPEND_ACTION),
        ],
    )
}

fn configure_scroll_anchor(session: &mut Session) -> Result<(), termite::Error> {
    session.set_stylesheet(
        "#anchored { height: 5; layout: stream; overflow-y: auto; scrollbar-visibility: hidden; }",
    )?;
    session.submit(anchored_feed(ANCHORED_ROWS))?;
    session.anchor_scroll(ANCHORED_FEED, true)
}

/// An expandable header whose clock shows the host's local time.
fn configure_header_clock(session: &mut Session) -> Result<(), Box<dyn std::error::Error>> {
    session.set_title("Clock")?;
    session.submit(Node::column(
        1,
        vec![
            Node::header_with_action(
                2,
                HeaderOptions {
                    expand_on_click: true,
                    ..HeaderOptions::default()
                },
                HeaderAction {
                    label: "Menu".into(),
                    action: 71,
                },
            )
            .with_header_clock(HeaderClock::new(ClockFormat::parse("%H:%M:%S")?)),
            Node::label(3, "Body"),
        ],
    ))?;
    Ok(())
}

/// A half-width label and a field subscribed to component notifications.
fn configure_component_notifications(session: &mut Session) -> Result<(), termite::Error> {
    session.set_stylesheet("#half { width: 50%; }")?;
    session.submit(Node::column(
        1,
        vec![
            Node::label(2, "Half").identified("half"),
            Node::widget(
                3,
                Widget::editor(Editor::new(EditMode::Field, "hello world"), 1),
            ),
        ],
    ))?;
    session.set_component_notifications(2, true)?;
    session.set_component_notifications(3, true)
}

/// A deferred button and a staged column that mount after the first frames.
fn configure_deferred_mount(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::column(
        1,
        vec![
            Node::label(2, "Ready"),
            Node::button(3, "Lazy", 61).deferred(),
            Node::label(4, "Tail"),
            Node::column(
                5,
                ["s1", "s2", "s3"]
                    .into_iter()
                    .zip(6..)
                    .map(|(text, key)| Node::label(key, text))
                    .collect(),
            )
            .staged(Duration::from_millis(300)),
        ],
    ))
}

/// An item grid whose columns follow the browser viewport width. The button
/// shares a row with a two-line item, so it stretches to two rows.
/// A focused editor with a cursor line, bracket matching and a blinking caret.
fn configure_editor_decorations(session: &mut Session) -> Result<(), Box<dyn std::error::Error>> {
    let mut editor = Editor::new(EditMode::Document, "f(x) {\n}");
    let background = |index| TextStyle {
        background: Some(Color::Indexed(index)),
        ..TextStyle::default()
    };
    editor.set_cursor_decorations(Some(background(236)), Some(background(3)))?;
    editor.caret_blink = true;
    session.submit(Node::widget(1, Widget::editor(editor, 3)))?;
    session.focus(1)?;
    Ok(())
}

fn configure_item_grid(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::column(
        1,
        vec![
            Node::column(
                10,
                vec![
                    Node::button(11, "Go", 71),
                    Node::rich_text(12, RichText::plain("Two\nlines")),
                    Node::label(13, "I2"),
                    Node::label(14, "I3"),
                    Node::label(15, "I4"),
                ],
            )
            .item_grid(10),
            Node::label(2, "After"),
        ],
    ))
}

fn configure_maximize(session: &mut Session) -> Result<(), termite::Error> {
    let field =
        |key, value| Node::widget(key, Widget::editor(Editor::new(EditMode::Field, value), 1));
    session.submit(Node::column(
        1,
        vec![
            Node::row(10, vec![field(11, "alpha"), field(12, "beta")]).maximizable(true),
            field(13, "outside"),
            Node::label(14, "Label"),
            Node::footer(15, FooterOptions::default()),
        ],
    ))?;
    session.set_stylesheet("Footer:maximized-view { background: #445566; }")?;
    for (function, label, action) in [(5, "Max", MAXIMIZE_ACTION), (6, "Restore", RESTORE_ACTION)] {
        session.bind_key(
            BindingScope::Global,
            KeyBinding {
                shortcut: Shortcut {
                    key: KeySymbol::Function(function),
                    modifiers: Modifiers::default(),
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    Ok(())
}

/// A small form for the live inspector: a styled title and two buttons.
fn configure_devtools(session: &mut Session) -> Result<(), termite::Error> {
    session.submit(Node::column(
        1,
        vec![
            Node::label(2, "Inspector demo")
                .identified("title")
                .class("hero"),
            Node::button(3, "Save", 7)
                .identified("save")
                .class("primary"),
            Node::button(4, "Quit", 8),
        ],
    ))?;
    session.set_stylesheet(
        "button { color: #ff0000; }\n.primary { color: #ffff00; }\n#save { color: #00ff00; }",
    )
}

/// Tabs wider than the viewport, with an animated track and a scrolling label row.
fn configure_tab_track(session: &mut Session) -> Result<(), termite::Error> {
    let panes = [
        ("One", "First"),
        ("表格", "Table"),
        ("Three", "Third"),
        ("Four", "Fourth"),
    ]
    .into_iter()
    .zip(11..)
    .map(|((label, body), key)| Pane {
        label: label.into(),
        node: Node::label(key, body),
    })
    .collect();
    session.submit(
        Node::tabs_with_strip(
            10,
            panes,
            None,
            TabStrip {
                divider: Some("|".into()),
                ..TabStrip::default()
            },
        )
        .with_tab_track(TabTrack::default()),
    )?;
    session.focus(10)
}

/// A grammar-backed editor when the library has the optional syntax feature.
fn configure_syntax(session: &mut Session) -> Result<(), termite::Error> {
    if !termite::syntax_highlighting_available() {
        eprintln!("SyntaxUnavailable");
        return session.submit(Node::label(1, "unavailable"));
    }
    session.define_syntax_theme(
        "browser",
        termite::SyntaxTheme::new().style(
            "string",
            termite::SyntaxStyle::new()
                .foreground(Color::Indexed(2))
                .italic(true),
        ),
    )?;
    session.define_syntax_profile(
        "browser",
        termite::SyntaxProfile::new("json", "browser").query("(string) @string"),
    )?;
    let mut editor = Editor::new(EditMode::Document, r#"["ab"]"#);
    editor.syntax_profile = Some("browser".into());
    session.submit(Node::widget(
        1,
        termite::Widget::Editor(Box::new(termite::EditorWidget::new(editor, 2))),
    ))?;
    session.focus(1)
}

fn configure_screen_overlay(session: &mut Session) -> Result<(), termite::Error> {
    // Allow slow automated browsers to complete a click chain on the realtime clock.
    session.set_click_interval(std::time::Duration::from_secs(2))?;
    session.set_stylesheet(
        "#clip { width: 8; height: 3; overflow-y: auto; scrollbar-visibility: hidden; }
         #stage { background: black; }
         #veil { opacity: 50%; }
         #raised { overlay: screen; width: 8; height: 1; offset: 12 1; constrain: inside; color: white; }
         #tail { height: 5; }
         #after { background: #008000; transition: background 600ms linear 100ms; }
         #after:hover { background: #ff0000; }",
    )?;
    let shapes = [Color::Indexed(1), Color::Indexed(4)]
        .into_iter()
        .enumerate()
        .map(|(offset, color)| MarkerShape {
            geometry: DrawingShape::Point {
                at: Point {
                    x: 0,
                    y: offset as i32,
                },
            },
            style: TextStyle {
                foreground: Some(color),
                ..TextStyle::default()
            },
        })
        .collect();
    let drawing = Node::drawing_with_steps(
        7,
        Size::new(8, 1),
        vec![DrawingStep::Markers(MarkerBatch {
            mode: MarkerMode::HalfBlock,
            shapes,
        })],
    );
    let chart = Node::chart_with_markers(
        8,
        Chart {
            x: ChartRange { min: 0, max: 100 },
            y: ChartRange { min: 0, max: 3 },
            rows: 3,
            legend: false,
            x_label: None,
            y_label: None,
            series: [
                (SeriesKind::Scatter, 0, 3),
                (SeriesKind::Scatter, 0, 2),
                (SeriesKind::Bar, 35, 3),
                (SeriesKind::Bar, 35, 3),
            ]
            .into_iter()
            .map(|(kind, x, y)| ChartSeries {
                name: String::new(),
                kind,
                points: vec![ChartPoint { x, y }],
                marker: None,
            })
            .collect(),
        },
        vec![
            Some(MarkerMode::HalfBlock),
            Some(MarkerMode::HalfBlock),
            Some(MarkerMode::Braille),
            Some(MarkerMode::Dot),
        ],
    );
    let tree = Tree::new(
        vec![TreeEntry {
            key: 101,
            label: "Root\nFolder description".into(),
            children: TreeChildren::Branch(
                ["Alpha", "Beta"]
                    .into_iter()
                    .enumerate()
                    .map(|(index, label)| TreeEntry {
                        key: 102 + index as u64,
                        label: label.into(),
                        children: TreeChildren::Leaf,
                    })
                    .collect(),
            ),
        }],
        3,
    );
    session.submit(
        Node::column(
            1,
            vec![
                Node::column(
                    2,
                    vec![
                        Node::label(3, "Anchor"),
                        Node::column(11, vec![Node::button(4, "Raised", 52).identified("raised")])
                            .identified("veil"),
                        Node::label(5, "Tail").identified("tail"),
                    ],
                )
                .identified("clip"),
                Node::label(6, "Mode\tOverlay").with_text_selection(true),
                drawing,
                chart,
                Node::widget(
                    9,
                    Widget::Choice(Choice::new(
                        ChoiceKind::Options,
                        "ABCDE"
                            .chars()
                            .enumerate()
                            .map(|(index, label)| ChoiceItem {
                                key: index as u64 + 1,
                                label: if label == 'B' {
                                    "B\nDetails".into()
                                } else {
                                    label.to_string()
                                },
                                disabled: index == 3,
                                separator: false,
                            })
                            .collect(),
                        3,
                    )),
                ),
                Node::widget(10, Widget::tree(tree)),
                Node::widget(
                    12,
                    Widget::Choice(
                        Choice::new(
                            ChoiceKind::Select,
                            ["North", "East", "South", "West"]
                                .into_iter()
                                .enumerate()
                                .map(|(index, label)| ChoiceItem {
                                    key: index as u64 + 1,
                                    label: label.into(),
                                    disabled: index == 1,
                                    separator: false,
                                })
                                .collect(),
                            termite::FLOATING_SELECT_ROWS,
                        )
                        .with_presentation(SelectPresentation::Floating)
                        .with_search(true)
                        .initially_selected([1]),
                    ),
                ),
                Node::label(13, "After")
                    .with_text_selection(true)
                    .identified("after"),
                Node::progress_bar(
                    14,
                    ProgressBar::new(4.5, Some(8.0))
                        .with_gradient(GradientStop::even(&[
                            Color::Rgb(255, 0, 0),
                            Color::Rgb(0, 0, 255),
                        ]))
                        .with_slots(true, true, false),
                ),
                // A styled entry whose inline target reports before the tree's own outcome.
                Node::widget(
                    15,
                    Widget::tree(
                        Tree::new(
                            vec![TreeEntry {
                                key: 201,
                                label: "Go".into(),
                                children: TreeChildren::Leaf,
                            }],
                            1,
                        )
                        .with_styled_label(
                            201,
                            AttributedRichText::from_markup("[action=81]界[/] go")
                                .expect("valid markup"),
                        ),
                    ),
                ),
                // An integer field of at most four graphemes on the row below.
                Node::widget(16, Widget::editor(restricted_field(), 1)),
            ],
        )
        .identified("stage"),
    )
}

/// An integer field of at most four graphemes that rejects other edits.
fn restricted_field() -> Editor {
    let mut editor = Editor::new(EditMode::Field, "");
    editor
        .set_restriction(Some(
            FieldRestriction::new()
                .input_type(FieldInputType::Integer)
                .max_length(std::num::NonZeroUsize::new(4).expect("nonzero length"))
                .bell(true),
        ))
        .expect("field restriction");
    editor
}

fn configure_workspace(session: &mut Session) -> Result<(), Box<dyn std::error::Error>> {
    session.set_title("Termite browser · A界")?;
    let editor = Editor::new(EditMode::Field, "");
    session.submit(Node::column(
        1,
        vec![
            Node::header(
                2,
                HeaderOptions {
                    tall: false,
                    expand_on_click: true,
                },
            )
            .identified("heading"),
            Node::widget(3, Widget::editor(editor, 1)),
            Node::button(4, "Action", 42),
            Node::footer_with_groups(
                5,
                FooterOptions {
                    animated_scroll: true,
                },
                FooterPresentation {
                    compact: true,
                    deduplicate_actions: true,
                },
                vec![FooterGroup {
                    label: "Commands".into(),
                    actions: vec![43, 44],
                    compact: true,
                }],
            ),
            Node::attributed_text(
                6,
                AttributedRichText::from_markup(
                    "[blink]Slow[/] [rapid-blink]Fast[/] [hidden blink]H[/]",
                )?,
            ),
        ],
    ))?;
    for (key, label, action) in [('k', "Open", 43), ('j', "Alias", 43), ('v', "View", 44)] {
        session.bind_key(
            BindingScope::Screen,
            KeyBinding {
                shortcut: Shortcut {
                    key: KeySymbol::Character(key),
                    modifiers: Modifiers::default(),
                },
                action,
                label: label.into(),
                priority: 0,
                repeat: false,
                id: None,
            },
        )?;
    }
    session
        .set_stylesheet("#heading { text-style: italic uu overline; underline-color: cyan; }")?;
    Ok(())
}
