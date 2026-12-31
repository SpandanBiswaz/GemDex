use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

pub enum TrayAction {
    OpenDrawer,
    ResetPosition,
    ToggleStartup,
    Quit,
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

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("GemDex — Edge Utility Drawer")
            .build()?;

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
