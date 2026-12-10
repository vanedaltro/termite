// These use the basic `Input`/`poll` model, deprecated since 0.6; they move to `InteractionInput` before 0.7 removes it.
#![allow(deprecated)]

use std::time::Duration;

use termite::{
    Calendar, CalendarDate, Chart, ChartPoint, ChartRange, ChartSeries, Color, Drawing,
    DrawingCommand, DrawingShape, Event, InteractionInput, KeyPhase, KeySymbol, Layer, Modifiers,
    Node, Point, Progress, SeriesKind, Session, Size, TextStyle, Theme, Widget, WidgetOutcome,
    sparkline,
};

fn line(session: &mut Session, row: u16) -> String {
    let frame = session.draw().unwrap();
    (0..frame.size().columns)
        .map(|column| frame.cell(column, row).unwrap().symbol.as_str())
        .collect()
}

#[test]
fn an_invalid_calendar_event_leaves_the_mounted_calendar_intact() {
    let mut session = Session::headless(Size::new(24, 8), Theme::default()).unwrap();
    termite::document::execute(&mut session, r#"{"op":"submit","root":{"kind":"calendar","key":1,"date":{"year":2024,"month":2,"day":29},"events":[{"date":{"year":2024,"month":2,"day":2},"attributes":{"strike":true}}]}}"#).unwrap();
    let before = session.draw().unwrap();
    assert!(before.text_attributes(16, 2).unwrap().strike);
    assert!(matches!(
        termite::document::execute(
            &mut session,
            r#"{"op":"submit","root":{"kind":"calendar","key":1,"date":{"year":2024,"month":3,"day":1},"events":[{"date":{"year":2024,"month":2,"day":30},"attributes":{"italic":true}}]}}"#
        ),
        Err(termite::document::DocumentError::Runtime(
            termite::Error::InvalidView(termite::ViewError::InvalidWidget(1))
        ))
    ));
    assert_eq!(session.draw().unwrap(), before);
}

#[test]
fn calendar_navigation_places_leap_day_and_keeps_it_highlighted_after_resize() {
    let start = CalendarDate {
        year: 2024,
        month: 1,
        day: 31,
    };
    let leap = CalendarDate {
        year: 2024,
        month: 2,
        day: 29,
    };
    let calendar = Calendar::new(start, [leap]).unwrap();
    let mut session = Session::headless(Size::new(24, 8), Theme::default()).unwrap();
    session
        .submit(Node::widget(1, Widget::Calendar(calendar)))
        .unwrap();
    session
        .inject_interaction(InteractionInput::Key {
            key: KeySymbol::PageDown,
            phase: KeyPhase::Press,
            modifiers: Modifiers::default(),
        })
        .unwrap();
    assert_eq!(
        session
            .poll_interaction(Duration::ZERO)
            .unwrap()
            .unwrap()
            .outcome,
        Event::Updated
    );
    assert_eq!(
        session.poll_widget().unwrap().unwrap().outcome,
        WidgetOutcome::DateSelected {
            date: leap,
            activated: false
        }
    );
    assert_eq!(&line(&mut session, 0)[..13], "February 2024");
    let frame = session.draw().unwrap();
    assert_eq!(frame.cell(12, 6).unwrap().symbol, "2");
    assert_eq!(frame.cell(13, 6).unwrap().symbol, "9");
    assert_eq!(
        frame.cell(13, 6).unwrap().style.background,
        Color::Indexed(4)
    );

    session
        .inject(termite::Input::Resize(Size::new(14, 7)))
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
    assert_eq!(session.draw().unwrap().cell(13, 6).unwrap().symbol, "9");
}

#[test]
fn drawing_paints_in_order_and_clips_writes_without_erasing_gaps() {
    let pt = |x, y| Point { x, y };
    let draw = |shape, marker| DrawingCommand {
        shape,
        marker,
        style: TextStyle::default(),
    };
    let drawing = Node::drawing(
        3,
        Drawing {
            columns: 6,
            rows: 3,
            commands: vec![
                draw(
                    DrawingShape::Line {
                        from: pt(-20, 0),
                        to: pt(20, 0),
                    },
                    '-',
                ),
                draw(
                    DrawingShape::Fill {
                        at: pt(2, 0),
                        width: 6,
                        height: 2,
                    },
                    '+',
                ),
                draw(
                    DrawingShape::Clear {
                        at: pt(3, 0),
                        width: 1,
                        height: 1,
                    },
                    '?',
                ),
                draw(
                    DrawingShape::Pattern {
                        at: pt(1, 1),
                        lines: vec!["星a".into()],
                    },
                    '?',
                ),
                draw(
                    DrawingShape::Braille {
                        dots: vec![pt(0, 8), pt(1, 11)],
                    },
                    '?',
                ),
            ],
        },
    );
    let mut session = Session::headless(Size::new(10, 3), Theme::default()).unwrap();
    let base = Node::column(
        2,
        vec![
            Node::label(4, "abcdefghij"),
            Node::label(5, "abcdefghij"),
            Node::label(6, "abcdefghij"),
        ],
    );
    session
        .submit(Node::layers(
            1,
            base,
            vec![Layer {
                x: 1,
                y: 0,
                size: Size::new(6, 3),
                node: drawing,
            }],
        ))
        .unwrap();
    assert_eq!(line(&mut session, 0), "a--+ ++hij");
    assert_eq!(line(&mut session, 1), "ab星a++hij");
    assert_eq!(line(&mut session, 2), "a⢁cdefghij");
}

#[test]
fn charts_clip_out_of_range_samples_and_indicators_keep_their_label() {
    let chart = Chart {
        x: ChartRange { min: 0, max: 10 },
        y: ChartRange { min: 0, max: 10 },
        rows: 7,
        legend: true,
        x_label: Some("time".into()),
        y_label: Some("values".into()),
        series: vec![
            ChartSeries {
                name: "trend".into(),
                kind: SeriesKind::Line,
                marker: Some('o'),
                points: vec![ChartPoint { x: -10, y: 5 }, ChartPoint { x: 20, y: 5 }],
            },
            ChartSeries {
                name: "samples".into(),
                kind: SeriesKind::Scatter,
                marker: Some('X'),
                points: vec![ChartPoint { x: 12, y: 2 }, ChartPoint { x: 4, y: 9 }],
            },
        ],
    };
    let text = chart.display(20, 7);
    let cells = text.layout(20, 7);
    assert_eq!(
        cells
            .iter()
            .filter(|glyph| glyph.text == "X" && glyph.row < 6)
            .count(),
        1
    );
    assert!(
        cells
            .iter()
            .any(|glyph| glyph.text == "o" && glyph.column == 19)
    );
    let tiny = chart
        .display(5, 3)
        .layout(5, 3)
        .into_iter()
        .map(|glyph| glyph.text)
        .collect::<String>();
    assert!(tiny.contains("└"));

    let mut progress = Progress {
        label: "Build".into(),
        phase: 2,
        columns: 4,
        ..Progress::default()
    };
    let text = |progress: &Progress| {
        progress
            .display()
            .spans
            .into_iter()
            .map(|span| span.text)
            .collect::<String>()
    };
    assert_eq!(text(&progress), "Build ░░█░");
    progress.total = Some(4);
    progress.position = 2;
    assert_eq!(text(&progress), "Build ██░░ 50%");
    assert_eq!(
        sparkline(&[0, 6, 8, 12], 3, Some((0, 12))).spans[0].text,
        "▄▅█"
    );
}

#[test]
fn invalid_line_gauge_glyph_leaves_the_mounted_scene_intact() {
    use termite::{LineGauge, ViewError};

    let mut session = Session::headless(Size::new(10, 2), Theme::default()).unwrap();
    let mut gauge = LineGauge {
        position: 50,
        ..LineGauge::default()
    };
    session.submit(Node::line_gauge(1, gauge.clone())).unwrap();
    assert_eq!(line(&mut session, 0), " 50% ━━───");

    gauge.filled.symbol = '星';
    assert!(matches!(
        session.submit(Node::line_gauge(1, gauge)),
        Err(termite::Error::InvalidView(ViewError::InvalidWidget(1)))
    ));
    assert_eq!(line(&mut session, 0), " 50% ━━───");
}

#[test]
fn invalid_sparkline_options_preserve_the_mounted_plot() {
    use termite::{Sparkline, ViewError};

    let mut session = Session::headless(Size::new(3, 1), Theme::default()).unwrap();
    let mut plot = Sparkline {
        samples: vec![i64::MIN.into(), 0.into(), i64::MAX.into()],
        ..Sparkline::default()
    };
    session.submit(Node::sparkline(1, plot.clone())).unwrap();
    assert_eq!(line(&mut session, 0), " ▄█");

    plot.bounds = Some((1, 0));
    assert!(matches!(
        session.submit(Node::sparkline(1, plot.clone())),
        Err(termite::Error::InvalidView(ViewError::InvalidWidget(1)))
    ));
    plot.bounds = None;
    plot.symbols[4] = '界';
    assert!(matches!(
        session.submit(Node::sparkline(1, plot)),
        Err(termite::Error::InvalidView(ViewError::InvalidWidget(1)))
    ));
    assert_eq!(line(&mut session, 0), " ▄█");
}

fn resize(session: &mut Session, columns: u16, rows: u16) {
    session
        .inject(termite::Input::Resize(Size::new(columns, rows)))
        .unwrap();
    session.poll_interaction(Duration::ZERO).unwrap();
}

#[test]
// One bucket holding the single sample is a one-element array of ranges.
#[allow(clippy::single_range_in_vec_init)]
fn sparkline_buckets_cover_the_series_in_order() {
    use termite::sparkline_buckets;

    let ranges = |samples, columns| sparkline_buckets(samples, columns).collect::<Vec<_>>();
    assert_eq!(ranges(12, 3), [0..4, 4..8, 8..12]);
    assert_eq!(ranges(12, 5), [0..2, 2..4, 4..7, 7..9, 9..12]);
    assert_eq!(ranges(3, 6), [0..1, 1..2, 2..3]);
    assert_eq!(ranges(1, 4), [0..1]);
    assert!(ranges(0, 4).is_empty());
    assert!(ranges(5, 0).is_empty());
    assert_eq!(
        ranges(usize::MAX, 2),
        [0..usize::MAX / 2, usize::MAX / 2..usize::MAX]
    );
}

#[test]
fn summarized_sparklines_rebucket_the_full_series_on_resize() {
    use termite::{Sparkline, SparklineSummary};

    let samples = [1, 2, 2, 0, 4, 0, 4, 1, 8, 2, 8, 5];
    let plot = |summary| {
        Sparkline {
            samples: samples.iter().copied().map(Into::into).collect(),
            columns: 4,
            ..Sparkline::default()
        }
        .with_summary(summary)
    };
    let mut session = Session::headless(Size::new(4, 1), Theme::default()).unwrap();
    for (summary, wide, narrow) in [
        (SparklineSummary::Maximum, "▂▄██", "▂▄█"),
        (SparklineSummary::Mean, "▁▁▄▅", "▁▂▅"),
        (SparklineSummary::Minimum, "▁ ▁▂", "  ▂"),
    ] {
        resize(&mut session, 4, 1);
        session.submit(Node::sparkline(1, plot(summary))).unwrap();
        assert_eq!(line(&mut session, 0), wide);
        resize(&mut session, 3, 1);
        assert_eq!(line(&mut session, 0), narrow);
    }
}

#[test]
fn summarized_means_stay_fractional_and_extreme_values_do_not_overflow() {
    use termite::{Sparkline, SparklineSummary};

    let mut session = Session::headless(Size::new(2, 1), Theme::default()).unwrap();
    let mean = Sparkline {
        samples: vec![1.into(), 2.into(), 0.into(), 2.into()],
        columns: 2,
        bounds: Some((0, 2)),
        ..Sparkline::default()
    }
    .with_summary(SparklineSummary::Mean);
    session.submit(Node::sparkline(1, mean)).unwrap();
    assert_eq!(line(&mut session, 0), "▆▄");

    let extreme = Sparkline {
        samples: vec![
            i64::MAX.into(),
            i64::MAX.into(),
            i64::MIN.into(),
            i64::MIN.into(),
        ],
        columns: 2,
        ..Sparkline::default()
    }
    .with_summary(SparklineSummary::Mean);
    session.submit(Node::sparkline(1, extreme)).unwrap();
    assert_eq!(line(&mut session, 0), "█ ");
}

#[test]
fn an_invalid_sparkline_summary_leaves_the_mounted_plot_intact() {
    let mut session = Session::headless(Size::new(3, 1), Theme::default()).unwrap();
    termite::document::execute(
        &mut session,
        r#"{"op":"submit","root":{"kind":"sparkline","key":1,"samples":[1,2,2,0,4,0,4,1,8,2,8,5],"columns":3,"presentation":{"summary":"maximum"}}}"#,
    )
    .unwrap();
    let before = session.draw().unwrap();
    assert_eq!(line(&mut session, 0), "▂▄█");
    for summary in [r#""median""#, r#""Maximum""#, "1", "[]"] {
        let request = format!(
            r#"{{"op":"submit","root":{{"kind":"sparkline","key":1,"samples":[3,3,3],"columns":3,"presentation":{{"summary":{summary}}}}}}}"#
        );
        assert!(matches!(
            termite::document::execute(&mut session, &request),
            Err(termite::document::DocumentError::Syntax(_))
        ));
    }
    let inverted = r#"{"op":"submit","root":{"kind":"sparkline","key":1,"samples":[1,2,3],"columns":3,"bounds":[4,0],"presentation":{"summary":"mean"}}}"#;
    assert!(matches!(
        termite::document::execute(&mut session, inverted),
        Err(termite::document::DocumentError::Runtime(
            termite::Error::InvalidView(termite::ViewError::InvalidWidget(1))
        ))
    ));
    assert_eq!(session.draw().unwrap(), before);
}
