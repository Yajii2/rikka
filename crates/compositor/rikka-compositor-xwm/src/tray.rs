use std::borrow::Cow;

use rustc_hash::FxHashMap;
use x11rb_protocol::protocol::xproto::{
    AtomEnum, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ButtonPressEvent,
    ChangeWindowAttributesAux, ChangeWindowAttributesRequest, ClientMessageEvent,
    ConfigureWindowAux, ConfigureWindowRequest, CreateWindowAux, CreateWindowRequest,
    DestroyWindowRequest, EventMask, FreePixmapRequest, GetGeometryReply, GetGeometryRequest,
    GetImageReply, GetImageRequest, GetPropertyReply, GetPropertyRequest, ImageFormat, ImageOrder,
    KeyButMask, MapWindowRequest, ReparentWindowRequest, SetSelectionOwnerRequest, Setup,
    VisualClass, Visualid, WarpPointerRequest, Window, WindowClass,
};
use x11rb_protocol::protocol::{composite, damage};

use crate::error::{Error, Result};
use crate::event::XwmEvent;
use crate::fault::{Outcome, describe};
use crate::hints::decode_text;
use crate::link::Link;
use crate::pending::ExpectedReply;
use crate::window::XWindowId;
use crate::wire::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME, NONE, Reply, parse};
use crate::xwm::{Xwm, announce};

const REQUEST_DOCK: u32 = 0;
const EMBEDDED_NOTIFY: u32 = 0;
const XEMBED_VERSION: u32 = 0;
const HORIZONTAL: u32 = 0;
const ARGB_DEPTH: u8 = 32;
const OPAQUE_DEPTH: u8 = 24;
const PARKED: i16 = -4096;
const ALL_PLANES: u32 = u32::MAX;
const CLASS_WORDS: u32 = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayPicture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayButton {
    Left,
    Middle,
    Right,
    ScrollUp,
    ScrollDown,
    ScrollLeft,
    ScrollRight,
}

impl TrayButton {
    fn number(self) -> u8 {
        match self {
            TrayButton::Left => 1,
            TrayButton::Middle => 2,
            TrayButton::Right => 3,
            TrayButton::ScrollUp => 4,
            TrayButton::ScrollDown => 5,
            TrayButton::ScrollLeft => 6,
            TrayButton::ScrollRight => 7,
        }
    }

    fn held(self) -> KeyButMask {
        match self {
            TrayButton::Left => KeyButMask::BUTTON1,
            TrayButton::Middle => KeyButMask::BUTTON2,
            TrayButton::Right => KeyButMask::BUTTON3,
            TrayButton::ScrollUp => KeyButMask::BUTTON4,
            TrayButton::ScrollDown => KeyButMask::BUTTON5,
            TrayButton::ScrollLeft | TrayButton::ScrollRight => KeyButMask::default(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Tray {
    manager: Window,
    byte_order: ImageOrder,
    icons: FxHashMap<XWindowId, Icon>,
    stale: Vec<XWindowId>,
}

#[derive(Debug)]
struct Icon {
    container: Window,
    name: String,
    damage: damage::Damage,
    size: Option<(u16, u16)>,
    damaged: bool,
    reading: bool,
}

impl Tray {
    pub(crate) fn start(link: &mut Link, setup: &Setup) -> Outcome<Tray> {
        let atoms = link.atoms;
        let manager = link.helper_window(EventMask::NO_EVENT)?;
        link.set_cardinals(manager, atoms._NET_SYSTEM_TRAY_ORIENTATION, &[HORIZONTAL])?;
        if let Some(visual) = argb_visual(setup) {
            link.set_words(
                manager,
                atoms._NET_SYSTEM_TRAY_VISUAL,
                AtomEnum::VISUALID.into(),
                &[visual],
            )?;
        }
        link.wire.send(SetSelectionOwnerRequest {
            owner: manager,
            selection: atoms._NET_SYSTEM_TRAY_S0,
            time: CURRENT_TIME,
        })?;
        announce(link, atoms._NET_SYSTEM_TRAY_S0, manager)?;
        Ok(Tray {
            manager,
            byte_order: setup.image_byte_order,
            icons: FxHashMap::default(),
            stale: Vec::new(),
        })
    }
}

impl Xwm {
    pub fn press_tray_icon(
        &mut self,
        icon: XWindowId,
        button: TrayButton,
        at: (i32, i32),
    ) -> Result<()> {
        let Some(docked) = self.tray.as_ref().and_then(|tray| tray.icons.get(&icon)) else {
            return Err(Error::UnknownWindow(icon));
        };
        let (width, height) = docked.size.unwrap_or((1, 1));
        let root = self.link.root;
        let coordinate = |value: i32| {
            i16::try_from(value).unwrap_or(if value < 0 { i16::MIN } else { i16::MAX })
        };
        self.link.wire.send(WarpPointerRequest {
            src_window: NONE,
            dst_window: root,
            src_x: 0,
            src_y: 0,
            src_width: 0,
            src_height: 0,
            dst_x: coordinate(at.0),
            dst_y: coordinate(at.1),
        })?;
        for (response_type, state) in [
            (BUTTON_PRESS_EVENT, KeyButMask::default()),
            (BUTTON_RELEASE_EVENT, button.held()),
        ] {
            let event = ButtonPressEvent {
                response_type,
                detail: button.number(),
                sequence: 0,
                time: CURRENT_TIME,
                root,
                event: icon.raw(),
                child: NONE,
                root_x: coordinate(at.0),
                root_y: coordinate(at.1),
                event_x: i16::try_from(width / 2).unwrap_or(0),
                event_y: i16::try_from(height / 2).unwrap_or(0),
                state,
                same_screen: true,
            };
            self.link
                .send_event(icon.raw(), EventMask::NO_EVENT, event)?;
        }
        Ok(())
    }

    pub(crate) fn tray_message(&mut self, message: &ClientMessageEvent) -> Outcome<bool> {
        let Some(tray) = &self.tray else {
            return Ok(false);
        };
        if message.window != tray.manager
            || message.type_ != self.link.atoms._NET_SYSTEM_TRAY_OPCODE
        {
            return Ok(false);
        }
        let data = message.data.as_data32();
        if data[1] == REQUEST_DOCK {
            self.dock(XWindowId::new(data[2]))?;
        }
        Ok(true)
    }

    fn dock(&mut self, icon: XWindowId) -> Outcome {
        let Some(tray) = &self.tray else {
            return Ok(());
        };
        if tray.icons.contains_key(&icon) {
            return Ok(());
        }
        let link = &mut self.link;
        let container = link.wire.generate_id()?;
        link.wire.send(CreateWindowRequest {
            depth: COPY_DEPTH_FROM_PARENT,
            wid: container,
            parent: link.root,
            x: PARKED,
            y: PARKED,
            width: 1,
            height: 1,
            border_width: 0,
            class: WindowClass::INPUT_OUTPUT,
            visual: COPY_FROM_PARENT,
            value_list: Cow::Owned(CreateWindowAux::new().override_redirect(1)),
        })?;
        link.wire.send(composite::RedirectSubwindowsRequest {
            window: container,
            update: composite::Redirect::MANUAL,
        })?;
        link.wire.send(ChangeWindowAttributesRequest {
            window: icon.raw(),
            value_list: Cow::Owned(
                ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
            ),
        })?;
        link.wire.send(ReparentWindowRequest {
            window: icon.raw(),
            parent: container,
            x: 0,
            y: 0,
        })?;
        link.wire.send(MapWindowRequest { window: icon.raw() })?;
        link.wire.send(MapWindowRequest { window: container })?;
        let damage = link.wire.generate_id()?;
        link.wire.send(damage::CreateRequest {
            damage,
            drawable: icon.raw(),
            level: damage::ReportLevel::NON_EMPTY,
        })?;
        let sequence = link.wire.ask(GetGeometryRequest {
            drawable: icon.raw(),
        })?;
        self.pending
            .expect(sequence, ExpectedReply::TrayGeometry { icon });
        let sequence = link.wire.ask(GetPropertyRequest {
            delete: false,
            window: icon.raw(),
            property: AtomEnum::WM_CLASS.into(),
            type_: AtomEnum::STRING.into(),
            long_offset: 0,
            long_length: CLASS_WORDS,
        })?;
        self.pending
            .expect(sequence, ExpectedReply::TrayClass { icon });
        let embedded = ClientMessageEvent::new(
            32,
            icon.raw(),
            link.atoms._XEMBED,
            [CURRENT_TIME, EMBEDDED_NOTIFY, 0, container, XEMBED_VERSION],
        );
        link.send_event(icon.raw(), EventMask::NO_EVENT, embedded)?;
        if let Some(tray) = &mut self.tray {
            tray.icons.insert(
                icon,
                Icon {
                    container,
                    name: String::new(),
                    damage,
                    size: None,
                    damaged: false,
                    reading: false,
                },
            );
        }
        Ok(())
    }

    pub(crate) fn tray_damaged(&mut self, notify: &damage::NotifyEvent) {
        let icon = XWindowId::new(notify.drawable);
        let Some(tray) = &mut self.tray else {
            return;
        };
        let Some(docked) = tray.icons.get_mut(&icon) else {
            return;
        };
        docked.damaged = true;
        if !tray.stale.contains(&icon) {
            tray.stale.push(icon);
        }
    }

    pub(crate) fn tray_icon_moved(&mut self, icon: XWindowId, parent: Window) -> Outcome {
        let stays = self
            .tray
            .as_ref()
            .and_then(|tray| tray.icons.get(&icon))
            .is_some_and(|docked| docked.container == parent);
        match stays {
            true => Ok(()),
            false => self.undock(icon, true),
        }
    }

    pub(crate) fn undock(&mut self, icon: XWindowId, alive: bool) -> Outcome {
        let Some(docked) = self.tray.as_mut().and_then(|tray| tray.icons.remove(&icon)) else {
            return Ok(());
        };
        if alive {
            self.link.wire.send(damage::DestroyRequest {
                damage: docked.damage,
            })?;
        }
        self.link.wire.send(DestroyWindowRequest {
            window: docked.container,
        })?;
        self.events.push(XwmEvent::TrayIconGone { icon });
        Ok(())
    }

    pub(crate) fn read_tray(&mut self) -> Outcome {
        let Some(tray) = &mut self.tray else {
            return Ok(());
        };
        let stale = std::mem::take(&mut tray.stale);
        for icon in stale {
            let Some(tray) = &mut self.tray else {
                return Ok(());
            };
            let Some(docked) = tray.icons.get_mut(&icon) else {
                continue;
            };
            let Some((width, height)) = docked.size.filter(|_| !docked.reading) else {
                continue;
            };
            docked.damaged = false;
            docked.reading = true;
            let damage = docked.damage;
            let link = &mut self.link;
            link.wire.send(damage::SubtractRequest {
                damage,
                repair: NONE,
                parts: NONE,
            })?;
            let pixmap = link.wire.generate_id()?;
            link.wire.send(composite::NameWindowPixmapRequest {
                window: icon.raw(),
                pixmap,
            })?;
            let sequence = link.wire.ask(GetImageRequest {
                format: ImageFormat::Z_PIXMAP,
                drawable: pixmap,
                x: 0,
                y: 0,
                width,
                height,
                plane_mask: ALL_PLANES,
            })?;
            link.wire.send(FreePixmapRequest { pixmap })?;
            self.pending.expect(
                sequence,
                ExpectedReply::TrayImage {
                    icon,
                    width,
                    height,
                },
            );
        }
        Ok(())
    }

    pub(crate) fn tray_geometry_read(&mut self, icon: XWindowId, reply: Reply) -> Outcome {
        let shape: GetGeometryReply = match reply {
            Ok(packet) => parse(&packet)?,
            Err(error) => {
                tracing::debug!("failed to measure tray icon {icon}: {}", describe(&error));
                return Ok(());
            }
        };
        let Some(tray) = &mut self.tray else {
            return Ok(());
        };
        let Some(docked) = tray.icons.get_mut(&icon) else {
            return Ok(());
        };
        let size = (shape.width.max(1), shape.height.max(1));
        docked.size = Some(size);
        if docked.damaged && !tray.stale.contains(&icon) {
            tray.stale.push(icon);
        }
        let container = docked.container;
        self.link.wire.send(ConfigureWindowRequest {
            window: container,
            value_list: Cow::Owned(
                ConfigureWindowAux::new()
                    .width(u32::from(size.0))
                    .height(u32::from(size.1)),
            ),
        })?;
        Ok(())
    }

    pub(crate) fn tray_class_read(&mut self, icon: XWindowId, reply: Reply) -> Outcome {
        let class: GetPropertyReply = match reply {
            Ok(packet) => parse(&packet)?,
            Err(error) => {
                tracing::debug!(
                    "failed to read tray icon {icon} class: {}",
                    describe(&error)
                );
                return Ok(());
            }
        };
        let Some(docked) = self
            .tray
            .as_mut()
            .and_then(|tray| tray.icons.get_mut(&icon))
        else {
            return Ok(());
        };
        let mut parts = class.value.split(|byte| *byte == 0);
        let instance = decode_text(false, parts.next().unwrap_or_default());
        let class = decode_text(false, parts.next().unwrap_or_default());
        docked.name = if class.is_empty() { instance } else { class };
        Ok(())
    }

    pub(crate) fn tray_image_read(
        &mut self,
        icon: XWindowId,
        width: u16,
        height: u16,
        reply: Reply,
    ) -> Outcome {
        let Some(tray) = &mut self.tray else {
            return Ok(());
        };
        let byte_order = tray.byte_order;
        let Some(docked) = tray.icons.get_mut(&icon) else {
            return Ok(());
        };
        docked.reading = false;
        let name = docked.name.clone();
        if docked.damaged && !tray.stale.contains(&icon) {
            tray.stale.push(icon);
        }
        let image: GetImageReply = match reply {
            Ok(packet) => parse(&packet)?,
            Err(error) => {
                tracing::debug!("failed to read tray icon {icon}: {}", describe(&error));
                return Ok(());
            }
        };
        let Some(picture) = picture(&image, width, height, byte_order) else {
            tracing::debug!(
                "tray icon {icon} has an unreadable depth {} image",
                image.depth
            );
            return Ok(());
        };
        self.events.push(XwmEvent::TrayIconShown {
            icon,
            name,
            picture,
        });
        Ok(())
    }
}

fn argb_visual(setup: &Setup) -> Option<Visualid> {
    setup
        .roots
        .first()?
        .allowed_depths
        .iter()
        .filter(|depth| depth.depth == ARGB_DEPTH)
        .flat_map(|depth| &depth.visuals)
        .find(|visual| visual.class == VisualClass::TRUE_COLOR)
        .map(|visual| visual.visual_id)
}

fn picture(
    image: &GetImageReply,
    width: u16,
    height: u16,
    order: ImageOrder,
) -> Option<TrayPicture> {
    let translucent = match image.depth {
        ARGB_DEPTH => true,
        OPAQUE_DEPTH => false,
        _ => return None,
    };
    let count = usize::from(width) * usize::from(height);
    let words = image.data.get(..count * 4)?.as_chunks::<4>().0;
    let mut pixels = Vec::with_capacity(count * 4);
    for word in words {
        let value = match order {
            ImageOrder::MSB_FIRST => u32::from_be_bytes(*word),
            _ => u32::from_le_bytes(*word),
        };
        let [alpha, red, green, blue] = value.to_be_bytes();
        let alpha = if translucent { alpha } else { u8::MAX };
        pixels.extend_from_slice(&[
            straight(red, alpha),
            straight(green, alpha),
            straight(blue, alpha),
            alpha,
        ]);
    }
    Some(TrayPicture {
        width: u32::from(width),
        height: u32::from(height),
        pixels,
    })
}

fn straight(channel: u8, alpha: u8) -> u8 {
    match alpha {
        0 => 0,
        u8::MAX => channel,
        alpha => {
            let scaled = (u32::from(channel) * 255 + u32::from(alpha) / 2) / u32::from(alpha);
            u8::try_from(scaled.min(255)).unwrap_or(u8::MAX)
        }
    }
}
