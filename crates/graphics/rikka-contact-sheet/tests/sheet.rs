use rikka_contact_sheet::{
    ContactSheet, Error, GAP, MAX_PATCHES, MAX_SIDE, PATCH, Tile, tile_size,
};

fn solid(width: u32, height: u32, shade: u8, label: Option<&str>) -> Tile {
    Tile {
        width,
        height,
        rgba: [shade, shade, shade, 255]
            .into_iter()
            .cycle()
            .take(width as usize * height as usize * 4)
            .collect(),
        label: label.map(str::to_owned),
    }
}

#[test]
fn layouts_stay_within_provider_limits() {
    for (count, aspect) in [
        (1, 16.0 / 9.0),
        (12, 16.0 / 9.0),
        (30, 9.0 / 16.0),
        (64, 1.0),
    ] {
        let layout = tile_size(count, aspect, 640);
        let across = layout.columns * layout.width + (layout.columns - 1) * GAP;
        let down = layout.rows * layout.height + (layout.rows - 1) * GAP;
        assert!(layout.columns * layout.rows >= count as u32, "{layout:?}");
        assert!(across <= MAX_SIDE && down <= MAX_SIDE, "{layout:?}");
        assert!(
            across.div_ceil(PATCH) * down.div_ceil(PATCH) <= MAX_PATCHES,
            "{layout:?}"
        );
    }
}

#[test]
fn tiles_are_laid_left_to_right_with_labels() {
    let tiles = vec![
        solid(64, 36, 200, Some("00:00:01:00")),
        solid(64, 36, 100, None),
        solid(64, 36, 50, None),
    ];
    let png = ContactSheet::new(tiles, 2).png().expect("a sheet");
    let image = rikka_image::read(&png[..]).decode().expect("a png");
    assert_eq!(image.dimensions(), (64 * 2 + GAP, 36 * 2 + GAP));
    let pixels = image.rgba8();
    let at = |x: u32, y: u32| pixels[((y * image.width() + x) * 4) as usize];
    assert_eq!(at(60, 2), 200);
    assert_eq!(at(64 + GAP + 10, 10), 100);
    assert_eq!(at(10, 36 + GAP + 10), 50);
    assert!(at(4, 30) < 200, "the label darkens the corner");
}

#[test]
fn wrong_sizes_are_refused() {
    let mut tile = solid(8, 8, 0, None);
    tile.rgba.pop();
    assert!(matches!(
        ContactSheet::new(vec![tile], 1).png(),
        Err(Error::Size { .. })
    ));
    assert!(matches!(
        ContactSheet::new(Vec::new(), 1).png(),
        Err(Error::Empty)
    ));
}
