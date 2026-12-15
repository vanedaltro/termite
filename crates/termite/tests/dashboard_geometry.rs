use std::time::Duration;

use termite::InteractionInput;
use termite::{
    Dock, DrawText, Edge, Grid, GridItem, Layer, Node, Rect, Session, Size, Style, Theme, Track,
};

fn dashboard() -> Node {
    let activity = Node::scroll(
        7,
        Size::new(10, 3),
        0,
        1,
        Node::column(
            8,
            vec![
                Node::label(9, "zero"),
                Node::label(10, "one"),
                Node::label(11, "two"),
            ],
        ),
    );
    let grid = Node::grid(
        4,
        Grid {
            columns: vec![Track::Fraction(1), Track::Fraction(1), Track::Fraction(1)],
            rows: vec![Track::Cells(1), Track::Fraction(1)],
            column_gap: 1,
            row_gap: 0,
            children: vec![
                GridItem {
                    column: 0,
                    row: 0,
                    column_span: 2,
                    row_span: 1,
                    node: Node::label(5, "Dashboard"),
                },
                GridItem {
                    column: 0,
                    row: 1,
                    column_span: 2,
                    row_span: 1,
                    node: activity,
                },
            ],
        },
    );
    Node::dock(
        1,
        vec![Dock {
            edge: Edge::Bottom,
            length: 1,
            node: Node::label(2, "ready"),
        }],
        Node::layers(
            3,
            grid,
            vec![Layer {
                x: 5,
                y: 1,
                size: Size::new(1, 1),
                node: Node::canvas(
                    6,
                    vec![DrawText {
                        x: 0,
                        y: 0,
                        text: "XX".into(),
                        style: Style::default(),
                    }],
                ),
            }],
        ),
    )
}

#[test]
fn dashboard_layout_preserves_dock_and_clips_draw_commands() {
    let mut session = Session::headless(Size::new(11, 4), Theme::default()).unwrap();
    session.submit(dashboard()).unwrap();
    let first = session.draw().unwrap();
    assert_eq!(
        first.geometry().iter().find(|g| g.key == 2).unwrap().bounds,
        Rect::new(0, 3, 11, 1)
    );
    assert_eq!(
        first.geometry().iter().find(|g| g.key == 5).unwrap().bounds,
        Rect::new(0, 0, 7, 1)
    );
    assert_eq!(first.hit_test(5, 1), Some(6));
    assert_eq!(first.cell(0, 1).unwrap().symbol(), "o");
    assert_eq!(first.cell(0, 2).unwrap().symbol(), "t");
    assert_eq!(first.cell(5, 1).unwrap().symbol(), "X");
    assert_eq!(first.cell(6, 1).unwrap().symbol(), " ");

    session
        .inject_interaction(InteractionInput::Resize {
            columns: 9,
            rows: 3,
        })
        .unwrap();
    session
        .poll_interaction(Duration::ZERO)
        .map(outcome)
        .unwrap();
    let smaller = session.draw().unwrap();
    assert_eq!(
        smaller
            .geometry()
            .iter()
            .find(|g| g.key == 2)
            .unwrap()
            .bounds,
        Rect::new(0, 2, 9, 1)
    );
    assert_eq!(
        smaller
            .geometry()
            .iter()
            .find(|g| g.key == 5)
            .unwrap()
            .bounds,
        Rect::new(0, 0, 6, 1)
    );
    assert_eq!(smaller.hit_test(5, 1), Some(6));
}

/// What a polled input did, or `Event::Idle` when nothing arrived.
fn outcome(routed: Option<termite::RoutedInput>) -> termite::Event {
    routed.map_or(termite::Event::Idle, |routed| routed.outcome)
}
