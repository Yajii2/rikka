use rikka_compositor_caption::{Button, Caption, Part, TabRow, TabSlot};
use rikka_compositor_geometry::{Point, Rect, Size};

fn slot(starts_run: bool) -> TabSlot {
    TabSlot {
        closable: true,
        starts_run,
    }
}

fn framed() -> Caption {
    Caption::new(Size::new(800, 300)).with_tabs(TabRow {
        slots: vec![slot(true), slot(false), slot(true)],
        opens: true,
    })
}

#[test]
fn tabs_share_the_title_area_with_a_gap_between_applications() {
    let caption = framed();
    let x = |at: f64| caption.tab(at).expect("tabs").loc.x;
    assert_eq!(
        [x(0.0), x(1.0), x(2.0), x(3.0)],
        [12.0, 212.0, 420.0, 620.0]
    );
    assert_eq!(x(1.5), 316.0);
    assert_eq!(
        caption.new_tab(),
        Some(Rect::new(Point::new(620.0, 4.0), Size::new(30.0, 30.0)))
    );
    assert_eq!(
        caption.close(0),
        Some(Rect::new(Point::new(187.0, 8.0), Size::new(22.0, 22.0)))
    );
    assert_eq!(caption.slot_at(430.0), Some(2));
}

#[test]
fn points_name_the_tab_part_under_them() {
    let caption = framed();
    let cases = [
        ((100.0, 20.0), Some(Part::Tab(0))),
        ((195.0, 19.0), Some(Part::CloseTab(0))),
        ((300.0, 20.0), Some(Part::Tab(1))),
        ((416.0, 20.0), Some(Part::Title)),
        ((500.0, 20.0), Some(Part::Tab(2))),
        ((630.0, 20.0), Some(Part::NewTab)),
        ((655.0, 20.0), Some(Part::Title)),
        ((700.0, 20.0), Some(Part::Button(Button::Minimize))),
        ((100.0, 100.0), None),
    ];
    for ((x, y), expected) in cases {
        assert_eq!(caption.part_at(Point::new(x, y)), expected, "at ({x}, {y})");
    }
}

#[test]
fn a_well_holds_the_strip_inside_the_content() {
    let caption = Caption::within(
        Size::new(800, 600),
        Rect::new(Point::new(100, 5), Size::new(400, 30)),
    )
    .with_buttons(false)
    .with_tabs(TabRow {
        slots: vec![slot(true), slot(false)],
        opens: false,
    });
    assert!(!caption.is_framed());
    assert_eq!(caption.separator(), None);
    assert_eq!(caption.buttons().count(), 0);
    assert_eq!(caption.part_at(Point::new(150.0, 20.0)), Some(Part::Tab(0)));
    assert_eq!(caption.part_at(Point::new(350.0, 20.0)), Some(Part::Tab(1)));
    assert_eq!(caption.part_at(Point::new(150.0, 100.0)), None);
}
