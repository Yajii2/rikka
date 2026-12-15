use rikka_bus::Notifier;
use zbus::OwnedObjectPath;

use crate::icon::RawPixmap;
use crate::publish::{Heard, Press, Pressed, Publishing, Shared};
use crate::request::Scroll;
use crate::tooltip::RawTooltip;

const CATEGORY: &str = "ApplicationStatus";
const STATUS: &str = "Active";
const NO_MENU: &str = "/";
const HORIZONTAL: &str = "horizontal";

pub(crate) struct StatusItem {
    key: u64,
    shared: Shared,
    notifier: Notifier<Publishing>,
}

impl StatusItem {
    pub(crate) fn new(key: u64, shared: Shared, notifier: Notifier<Publishing>) -> StatusItem {
        StatusItem {
            key,
            shared,
            notifier,
        }
    }

    fn press(&self, press: Press) {
        self.notifier.notify(Heard::Pressed(Pressed {
            key: self.key,
            press,
        }));
    }

    fn pixmaps(&self) -> Vec<RawPixmap> {
        vec![RawPixmap::from_picture(&self.shared.lock().picture)]
    }
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl StatusItem {
    fn activate(&self, x: i32, y: i32) {
        self.press(Press::Activate { at: (x, y) });
    }

    fn secondary_activate(&self, x: i32, y: i32) {
        self.press(Press::Secondary { at: (x, y) });
    }

    fn context_menu(&self, x: i32, y: i32) {
        self.press(Press::ContextMenu { at: (x, y) });
    }

    fn scroll(&self, delta: i32, orientation: String) {
        self.press(Press::Scroll(
            match orientation.eq_ignore_ascii_case(HORIZONTAL) {
                true => Scroll::Horizontal(delta),
                false => Scroll::Vertical(delta),
            },
        ));
    }

    #[zbus(property)]
    fn category(&self) -> String {
        CATEGORY.to_owned()
    }

    #[zbus(property)]
    fn id(&self) -> String {
        self.shared.lock().name.clone()
    }

    #[zbus(property)]
    fn title(&self) -> String {
        self.shared.lock().title.clone()
    }

    #[zbus(property)]
    fn status(&self) -> String {
        STATUS.to_owned()
    }

    #[zbus(property)]
    fn icon_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<RawPixmap> {
        self.pixmaps()
    }

    #[zbus(property)]
    fn tool_tip(&self) -> RawTooltip {
        RawTooltip {
            icon_name: String::new(),
            icon_pixmap: Vec::new(),
            title: self.shared.lock().title.clone(),
            description: String::new(),
        }
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(NO_MENU).expect("the root object path is valid")
    }
}
