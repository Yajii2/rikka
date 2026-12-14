use rikka_types::Size;

use crate::support::{Running, alone};

const WIDTH: f32 = 640.0;

#[test]
fn resizing_keeps_every_line_in_its_row() {
    let _alone = alone();
    let mut running = Running::start("seq 1 120; printf 'ready'; exec cat");
    running.wait_shown("ready");

    for height in [200.0, 520.0, 260.0, 600.0, 330.0, 640.0] {
        running.resize(Size::new(WIDTH, height));
        assert_eq!(running.rows(), running.fresh_rows(), "at height {height}");
    }
}
