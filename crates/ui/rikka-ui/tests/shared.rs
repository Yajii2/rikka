use std::time::Instant;

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::Size;
use rikka_ui::*;

#[derive(State)]
struct Counter {
    plain: u32,
    tracked: Tracked<u32>,
}

fn shown(shared: &Shared<Counter>) -> Element {
    let counter = shared.get();
    text(format!("{} {}", counter.plain, *counter.tracked)).any()
}

fn window(shared: &Shared<Counter>) -> TypedUi<Shared<Counter>> {
    let mut ui = TypedUi::new(shared.handle(), shown, Theme::dark());
    ui.set_viewport(Size::new(200.0, 100.0), 1.0);
    ui.render(Rendering::new(&mut Scene::new()).with_time(Instant::now()));
    ui
}

#[test]
fn windows_sharing_state_see_each_others_changes() {
    let shared = Shared::new(Counter {
        plain: 0,
        tracked: Tracked::new(0),
    });
    let mut first = window(&shared);
    let mut second = window(&shared);
    assert!(!second.needs_render());

    first.update(|state| state.get_mut().plain = 1);
    assert!(second.needs_render());
    second.render(Rendering::new(&mut Scene::new()).with_time(Instant::now()));
    assert!(!second.needs_render());
    assert_eq!(second.inspect(|state| state.get().plain), 1);

    second.update(|state| state.get_mut().tracked.set(2));
    assert!(first.needs_render());
    assert_eq!(first.inspect(|state| *state.get().tracked), 2);
}

#[test]
fn shared_state_is_read_through_any_handle_between_windows() {
    let shared = Shared::new(Counter {
        plain: 5,
        tracked: Tracked::new(0),
    });
    let mut first = window(&shared);
    first.start(|counter: &mut Counter| counter.plain += 1);
    let mut second = window(&shared);
    assert_eq!(second.inspect(|state| state.get().plain), 6);
}
