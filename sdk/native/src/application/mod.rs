mod activation;
mod app_thread;
mod registration;
mod services;

use std::sync::Arc;

use rikka_app::Residency;
use rikka_app_manifest::LaunchFlag;
use rikka_ui_video::VideoStore;

use crate::ffi;
use crate::handlers::Callback;
use crate::localization;
use crate::window::WindowBuilder;

pub(crate) use activation::{Activation, RunningApp};
pub(crate) use app_thread::on_app_thread;
pub(crate) use services::{Services, current_services};

use activation::Activator;

#[derive(Debug)]
pub(crate) struct App {
    services: Arc<Services>,
    activate: Option<Callback<ffi::ActivationFn>>,
    keep_running: bool,
    windows: Vec<WindowBuilder>,
}

impl App {
    pub(crate) fn new(services: Services) -> App {
        App {
            services: services::install(services),
            activate: None,
            keep_running: false,
            windows: Vec::new(),
        }
    }

    pub(crate) fn services(&self) -> &Arc<Services> {
        &self.services
    }

    pub(crate) fn on_activate(&mut self, callback: Callback<ffi::ActivationFn>) {
        self.activate = Some(callback);
    }

    pub(crate) fn set_keep_running(&mut self, keep: bool) {
        self.keep_running = keep;
    }

    pub(crate) fn add_window(&mut self, window: WindowBuilder) {
        self.windows.push(window);
    }

    pub(crate) fn run(self) -> rikka_app::Result<()> {
        let App {
            services,
            activate,
            keep_running,
            windows,
        } = self;
        registration::ensure(&services);
        let residency = match keep_running {
            true => Residency::UntilQuit,
            false => Residency::WhileWindowsOpen,
        };
        let activator = Activator::new(activate, windows);
        let mut running = rikka_app::App::new(services.id())
            .i18n(localization::builder())
            .plays_video(VideoStore::default())
            .residency(residency)
            .on_activate(move |request| activator.activate(&request));
        let started_by_bus = std::env::args_os().any(|argument| {
            argument.to_str().and_then(LaunchFlag::parse) == Some(LaunchFlag::Service)
        });
        if started_by_bus {
            running = running.awaiting_activation();
        }
        let outcome = running.run();
        app_thread::detach();
        outcome
    }
}
