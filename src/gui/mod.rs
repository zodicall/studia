mod markdown;
mod math;
mod modals;
mod pomodoro;
#[cfg(all(test, feature = "gui-test"))]
mod tests;
pub(crate) mod theme;
mod views;
mod workspace;

use crate::{Result, app::App, i18n::Lang};
use gpui_kit::component::TitleBar;
use gpui_kit::{AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};
use std::path::Path;
use workspace::StudiaWorkspace;

pub fn run_with(root: &Path, lang: Lang) -> Result<()> {
    let mut app = App::open_with(root, lang)?;
    if app.session.is_none() {
        app.tab = 4;
    }
    let dark_mode = app
        .store
        .state("gui_theme")?
        .as_deref()
        .is_none_or(|v| v != "light");

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            workspace::bind_global_keys(cx);
            theme::install(dark_mode, cx);

            let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(920.), px(620.))),
                ..TitleBar::window_options()
            };

            let app_slot = std::cell::RefCell::new(Some(app));
            if let Ok((_, ws_entity)) = gpui_kit::open_window(options, cx, |window, cx| {
                let opened = app_slot
                    .borrow_mut()
                    .take()
                    .expect("window builder runs once");
                let entity = cx.new(|cx| StudiaWorkspace::new(opened, dark_mode, window, cx));
                let weak = entity.downgrade();
                window.on_window_should_close(cx, move |_, cx| {
                    let _ = weak.update(cx, |ws, _| {
                        ws.app.stop_listener();
                        if ws.app.lesson.is_some() {
                            let _ = ws.app.close_session();
                        } else {
                            let _ = ws.app.persist_active_session();
                        }
                    });
                    true
                });
                entity
            }) {
                let _ = ws_entity;
            }
        });
    Ok(())
}
