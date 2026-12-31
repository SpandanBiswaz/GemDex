use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub enum TrayAction {
    OpenDrawer,
    ResetPosition,
    ToggleStartup,
    Quit,
}

fn load_tray_icon() -> Option<Icon> {
    let bytes = include_bytes!("../../assets/gemdex-logo.png");
    let img = image::load_from_memory(bytes).ok()?;
    let resized = img
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let (w, h) = (resized.width(), resized.height());
    Icon::from_rgba(resized.into_raw(), w, h).ok()
}

/// Manages the Windows system tray icon and context menu.
pub struct TrayController {
    _icon: TrayIcon,
    open_id: tray_icon::menu::MenuId,
    reset_id: tray_icon::menu::MenuId,
    startup_item: CheckMenuItem,
    startup_id: tray_icon::menu::MenuId,
    quit_id: tray_icon::menu::MenuId,
}

impl TrayController {
    pub fn new(initial_startup: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let menu = Menu::new();
        let open = MenuItem::new("Open Drawer", true, None);
        let reset = MenuItem::new("Reset Position", true, None);
        let startup = CheckMenuItem::new("Launch at Startup", true, initial_startup, None);
        let quit = MenuItem::new("Quit", true, None);

        let open_id = open.id().clone();
        let reset_id = reset.id().clone();
        let startup_id = startup.id().clone();
        let quit_id = quit.id().clone();

        menu.append(&open)?;
        menu.append(&reset)?;
        menu.append(&startup)?;
        menu.append(&quit)?;

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("GemDex — Edge Utility Drawer");
        if let Some(icon) = load_tray_icon() {
            builder = builder.with_icon(icon);
        }
        let icon = builder.build()?;

        Ok(Self {
            _icon: icon,
            open_id,
            reset_id,
            startup_item: startup,
            startup_id,
            quit_id,
        })
    }

    pub fn set_startup_checked(&self, checked: bool) {
        self.startup_item.set_checked(checked);
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        let event = MenuEvent::receiver().try_recv().ok()?;
        if event.id == self.open_id {
            Some(TrayAction::OpenDrawer)
        } else if event.id == self.reset_id {
            Some(TrayAction::ResetPosition)
        } else if event.id == self.startup_id {
            Some(TrayAction::ToggleStartup)
        } else if event.id == self.quit_id {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }
}
