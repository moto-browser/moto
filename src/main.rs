// SPDX-License-Identifier: MPL-2.0

mod chrome;
mod db;
mod delegates;
mod input;
mod protocols;
mod rendering;
mod resources;
mod webxr;
mod window;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::str::FromStr;

use iced::event::Status;
use iced::futures::channel::mpsc::{self, Sender, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::widget::image::Handle as IcedImageHandle;
use iced::widget::rule::Style;
use iced::widget::shader::Shader;
use iced::widget::{Row, button, column, container, mouse_area, row, scrollable, text, text_input};
use iced::window::{self as IcedWindow, Id as IcedWindowId};
use iced::{Color, Element, Event, Length, Subscription, Task, Theme};
use iced_aw::menu::Item;
use iced_aw::{Menu, menu_bar, menu_items};
use servo::{
    EventLoopWaker, GamepadIndex, RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder,
    WebViewId,
};
use url::Url;

use crate::chrome::{menubar_button, menubar_history_item, menubar_list_item, tab};
use crate::db::{HistoryEntry, MotoDb, SiteInfo};
use crate::delegates::gamepad_delegate::MotoGamepadDelegate;
use crate::delegates::webview_delegate::{
    HistoryEvent, MotoWebViewDelegate, interaction_for_cursor,
};
use crate::input::handle_iced_event;
use crate::protocols::protocol_registry;
use crate::rendering::{ServoProgram, SharedFrame, render_servo};
use crate::webxr::XrDiscoveryWebXrRegistry;
use crate::window::MotoWindow;

// This is needed to ensure the proper GPU is chosen by Surfman (i.e. integrated vs discrete)
surfman::declare_surfman!();

/// Top-level app state passed around to iced.
struct MotoState {
    servo: Option<Servo>,
    gamepad_delegate: Option<Rc<MotoGamepadDelegate>>,
    webviews: HashMap<WebViewId, WebView>,
    favicons: Rc<RefCell<HashMap<WebViewId, IcedImageHandle>>>,
    history_events: Rc<RefCell<Vec<HistoryEvent>>>,
    history: Vec<HistoryEntry>,
    bookmarks: Vec<SiteInfo>,
    windows: HashMap<IcedWindowId, MotoWindow>,
    focused_window: Option<IcedWindowId>,
    db: MotoDb,
}

impl Default for MotoState {
    fn default() -> Self {
        Self {
            servo: None,
            gamepad_delegate: None,
            webviews: HashMap::new(),
            favicons: Default::default(),
            history_events: Default::default(),
            history: Vec::new(),
            bookmarks: Vec::new(),
            windows: HashMap::new(),
            focused_window: None,
            db: MotoDb::new(),
        }
    }
}

impl MotoState {
    fn reload_history(&mut self) {
        match self.db.get_history() {
            Ok(history) => self.history = history,
            Err(error) => eprintln!("Failed to load history: {error}"),
        }
    }

    fn reload_bookmarks(&mut self) {
        match self.db.get_bookmarks() {
            Ok(bookmarks) => self.bookmarks = bookmarks,
            Err(error) => eprintln!("Failed to load bookmarks: {error}"),
        }
    }

    fn process_history_events(&mut self) {
        let events: Vec<HistoryEvent> = self.history_events.borrow_mut().drain(..).collect();
        let mut history_changed = false;

        for event in events {
            let result = match event {
                HistoryEvent::Visit(url) => {
                    history_changed = true;
                    self.db.add_history_entry(url.as_str())
                }
                HistoryEvent::Title { url, title } => {
                    history_changed = true;
                    self.db.update_history_title(url.as_str(), &title)
                }
            };

            if let Err(error) = result {
                eprintln!("Failed to update history: {error}");
            }
        }

        if history_changed {
            self.reload_history();
        }
    }
}

fn initialize_servo(state: &mut MotoState, sender: mpsc::UnboundedSender<MotoServoEvent>) {
    state.reload_history();
    state.reload_bookmarks();

    let initial_window = state
        .focused_window
        .and_then(|id| state.windows.get_mut(&id))
        .expect("No focused window!");

    initial_window
        .rendering_context
        .make_current()
        .expect("Failed to make rendering context current");

    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(MotoEventLoop {
            sender: sender.clone(),
        }))
        .protocol_registry(protocol_registry())
        .build();
    servo.setup_logging();

    // Create delegates
    let gamepad_delegate = Rc::new(MotoGamepadDelegate::new(sender));

    // Setup WebXR
    let webxr_registry = XrDiscoveryWebXrRegistry::new_boxed();
    servo.register_webxr_registry(webxr_registry);

    let delegate = MotoWebViewDelegate::new(
        initial_window.address_bar.clone(),
        initial_window.cursor_state.clone(),
        initial_window.frame_dirty.clone(),
        state.favicons.clone(),
        state.history_events.clone(),
    );

    let webview = WebViewBuilder::new(&servo, initial_window.rendering_context.clone())
        .delegate(Rc::new(delegate))
        .gamepad_delegate(gamepad_delegate.clone())
        .url("moto:newtab".parse().unwrap())
        .build();

    let (width, height) = initial_window.viewport_size.get();
    if width > 0 && height > 0 {
        webview.resize((width, height).into());
    }

    initial_window.focused_webview = Some(webview.id());
    initial_window.tab_list.push(webview.id());
    state.webviews.insert(webview.id(), webview);
    state.gamepad_delegate = Some(gamepad_delegate);
    state.servo = Some(servo);
}

fn spin_servo(state: &mut MotoState) {
    if let Some(servo) = &mut state.servo {
        servo.spin_event_loop();
    }
    state.process_history_events();

    let dirty_windows: Vec<IcedWindowId> = state
        .windows
        .iter()
        .filter_map(|(id, w)| w.frame_dirty.get().then_some(*id))
        .collect();

    for window in dirty_windows {
        render_servo(state, window);
    }
}

#[derive(Clone)]
enum MotoMessage {
    InstallWaker(UnboundedSender<MotoServoEvent>),
    ServoWake,
    IcedEvent(Event, Status, IcedWindowId),
    AddressBarChanged(String, IcedWindowId),
    AddressBarSubmit(IcedWindowId),
    HistoryBack(IcedWindowId),
    HistoryForward(IcedWindowId),
    HistoryRemove(i64),
    HistoryClear,
    NavigateTo(IcedWindowId, String),
    Quit,
    ViewportResized((u32, u32), IcedWindowId),
    NewTab(IcedWindowId),
    CloseTab(WebViewId, IcedWindowId),
    TabSelected(WebViewId, IcedWindowId),
    RefreshTab(WebViewId),
    NewWindow,
    ToggleBookmark(String, String),
    Gamepad(gilrs::Event, String, GamepadIndex),
    Noop,
}

pub struct MotoEventLoop {
    sender: UnboundedSender<MotoServoEvent>,
}

impl EventLoopWaker for MotoEventLoop {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(MotoEventLoop {
            sender: self.sender.clone(),
        })
    }

    fn wake(&self) {
        let _ = self.sender.unbounded_send(MotoServoEvent::Wake);
    }
}

const WINDOW_ICON_BYTES: &[u8] = include_bytes!("../res/moto32.png");

fn window_icon() -> iced::window::Icon {
    iced::window::icon::from_file_data(WINDOW_ICON_BYTES, None)
        .expect("Failed to decode embedded window icon!")
}

fn theme(_state: &MotoState, _id: IcedWindowId) -> Theme {
    let mut palette = Theme::Dark.palette();

    // Replace primary (purple) color with orange.
    palette.primary = Color::from_rgb8(247, 119, 0);

    Theme::custom("Moto", palette)
}

fn main() -> iced::Result {
    iced::daemon(boot, update, view)
        .font(iced_aw::ICED_AW_FONT_BYTES)
        .subscription(subscription)
        .theme(theme)
        .run()
}

fn boot() -> (MotoState, Task<MotoMessage>) {
    let settings = iced::window::Settings {
        icon: Some(window_icon()),
        ..Default::default()
    };
    let (id, task) = IcedWindow::open(settings);
    let mut windows = HashMap::new();
    windows.insert(id, MotoWindow::default());
    let state = MotoState {
        windows,
        focused_window: Some(id),
        ..Default::default()
    };
    (state, task.discard())
}

fn update(state: &mut MotoState, message: MotoMessage) -> Task<MotoMessage> {
    match message {
        MotoMessage::InstallWaker(sender) => {
            if state.servo.is_none() {
                initialize_servo(state, sender);
            }
        }
        MotoMessage::ServoWake => {
            spin_servo(state);
        }
        MotoMessage::IcedEvent(event, status, window_id) => {
            return handle_iced_event(state, event, status, window_id);
        }
        MotoMessage::AddressBarChanged(url, window_id) => {
            state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!")
                .address_bar
                .replace(url);
        }
        MotoMessage::AddressBarSubmit(window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(id) = &window.focused_webview
                && let Ok(url) = window.address_bar.borrow().parse::<Url>()
                && let Some(w) = state.webviews.get(id)
            {
                w.load(url);
            }
        }
        MotoMessage::HistoryBack(window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(id) = &window.focused_webview {
                state.webviews.get(id).map(|w| w.go_back(1));
            }
        }
        MotoMessage::HistoryForward(window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(id) = &window.focused_webview {
                state.webviews.get(id).map(|w| w.go_forward(1));
            }
        }
        MotoMessage::HistoryRemove(id) => {
            if let Err(error) = state.db.remove_history_entry(id) {
                eprintln!("Failed to remove history entry: {error}");
            }
            state.reload_history();
        }
        MotoMessage::HistoryClear => {
            if let Err(error) = state.db.clear_history() {
                eprintln!("Failed to clear history: {error}");
            }
            state.reload_history();
        }
        MotoMessage::NavigateTo(window_id, url) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(id) = &window.focused_webview
                && let Ok(servo_url) = Url::from_str(&url)
            {
                *window.address_bar.borrow_mut() = servo_url.to_string();
                if let Some(w) = state.webviews.get(id) {
                    w.load(servo_url);
                }
            }
        }
        MotoMessage::Quit => {
            return iced::exit();
        }
        MotoMessage::ViewportResized((w, h), window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            window.viewport_size.set((w, h));

            if let Some(id) = &window.focused_webview
                && let Some(wv) = state.webviews.get(id)
            {
                wv.resize((w, h).into())
            }
        }
        MotoMessage::NewTab(window_id) => {
            let Some(servo) = &state.servo else {
                return Task::none();
            };
            let gamepad_delegate = state.gamepad_delegate.clone();
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            let delegate = MotoWebViewDelegate::new(
                window.address_bar.clone(),
                window.cursor_state.clone(),
                window.frame_dirty.clone(),
                state.favicons.clone(),
                state.history_events.clone(),
            );
            let mut builder = WebViewBuilder::new(servo, window.rendering_context.clone())
                .delegate(Rc::new(delegate))
                .url("https://duckduckgo.com".parse().unwrap());
            if let Some(gamepad_delegate) = gamepad_delegate {
                builder = builder.gamepad_delegate(gamepad_delegate);
            }
            let webview = builder.build();

            if let Some(old_id) = window.focused_webview.replace(webview.id())
                && let Some(w) = state.webviews.get(&old_id)
            {
                w.hide()
            }
            webview.show();
            window.tab_list.push(webview.id());
            state.webviews.insert(webview.id(), webview);
        }
        MotoMessage::CloseTab(id, window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some((_, w)) = state.webviews.remove_entry(&id) {
                w.hide();
            }
            window.tab_list.retain(|tab_id| *tab_id != id);
            if state.webviews.is_empty() {
                return iced::exit();
            } else if let Some(id) = window.tab_list.last()
                && let Some(w) = state.webviews.get(id)
            {
                w.show();
                window.focused_webview = Some(*id);
            }
        }
        MotoMessage::TabSelected(id, window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(old_id) = window.focused_webview.replace(id)
                && let Some(w) = state.webviews.get(&old_id)
            {
                w.hide();
            }
            if let Some(w) = state.webviews.get(&id) {
                w.show();
            }
            render_servo(state, window_id);
        }
        MotoMessage::RefreshTab(id) => {
            if let Some(w) = state.webviews.get(&id) {
                w.reload();
            }
        }
        MotoMessage::NewWindow => {
            let Some(servo) = &state.servo else {
                panic!("Could not find Servo!");
            };
            let gamepad_delegate = state.gamepad_delegate.clone();
            let settings = iced::window::Settings {
                icon: Some(window_icon()),
                ..Default::default()
            };
            let (id, task) = IcedWindow::open(settings);

            let mut new_window = MotoWindow::default();

            let delegate = MotoWebViewDelegate::new(
                new_window.address_bar.clone(),
                new_window.cursor_state.clone(),
                new_window.frame_dirty.clone(),
                state.favicons.clone(),
                state.history_events.clone(),
            );

            let mut builder = WebViewBuilder::new(servo, new_window.rendering_context.clone())
                .delegate(Rc::new(delegate))
                .url("https://www.servo.org/".parse().unwrap());
            if let Some(gamepad_delegate) = gamepad_delegate {
                builder = builder.gamepad_delegate(gamepad_delegate);
            }
            let webview = builder.build();

            let (width, height) = new_window.viewport_size.get();
            if width > 0 && height > 0 {
                webview.resize((width, height).into());
            }

            new_window.focused_webview = Some(webview.id());
            new_window.tab_list.push(webview.id());
            state.webviews.insert(webview.id(), webview);

            state.windows.insert(id, new_window);
            state.focused_window.replace(id);
            return task.discard();
        }
        MotoMessage::ToggleBookmark(url, title) => {
            let result = match state.bookmarks.iter().find(|bookmark| bookmark.url == url) {
                Some(bookmark) => state.db.remove_bookmark(&bookmark.url),
                None => state.db.add_bookmark(&url, &title),
            };
            if let Err(error) = result {
                eprintln!("Failed to update bookmark: {error}");
            }
            state.reload_bookmarks();
        }
        MotoMessage::Gamepad(event, name, index) => {
            let active_webview = state
                .focused_window
                .and_then(|id| state.windows.get(&id))
                .and_then(|window| window.focused_webview)
                .and_then(|id| state.webviews.get(&id))
                .cloned();
            if let (Some(delegate), Some(webview)) =
                (state.gamepad_delegate.as_ref(), active_webview)
            {
                delegate.handle_gamepad_events(event, name, index, webview);
            }
            spin_servo(state);
        }
        MotoMessage::Noop => {},
    }

    Task::none()
}

fn view(state: &MotoState, window_id: IcedWindowId) -> Element<'_, MotoMessage> {
    let window = state
        .windows
        .get(&window_id)
        .expect("Failed to get window!");
    let Some(id) = window.focused_webview else {
        return column![].into();
    };
    let webview = state.webviews.get(&id);
    let separator = || {
        Item::new(
            container(iced::widget::rule::horizontal(1))
                .padding([4, 0])
                .width(Length::Fill),
        )
        .close_on_click(false)
    };
    let mut history_items: Vec<Item<'_, _, _, _>> = state
        .history
        .iter()
        .map(|entry| {
            let label = if entry.title.trim().is_empty() {
                entry.url.clone()
            } else {
                entry.title.clone()
            };
            Item::new(menubar_history_item(
                label,
                entry.url.clone(),
                entry.id,
                window_id,
            ))
        })
        .collect();
    if history_items.is_empty() {
        history_items.push(Item::new(text("No history")));
    } else {
        history_items.push(separator());
        history_items.push(Item::new(menubar_list_item(
            "Clear History",
            MotoMessage::HistoryClear,
        )));
    }
    let history_menu = Menu::new(history_items).width(320);
    let is_bookmarked = state
        .bookmarks
        .iter()
        .any(|bookmark| bookmark.url == *window.address_bar.borrow());
    let bookmarks_menu = if !state.bookmarks.is_empty() {
        Menu::new(
            state
                .bookmarks
                .iter()
                .map(|bookmark| {
                    let label = if bookmark.title.trim().is_empty() {
                        bookmark.url.clone()
                    } else {
                        bookmark.title.clone()
                    };
                    Item::new(menubar_list_item(
                        label,
                        MotoMessage::NavigateTo(window_id, bookmark.url.clone()),
                    ))
                })
                .collect(),
        )
    } else {
        Menu::new(vec![Item::new(text("No bookmarks"))])
    };
    let tabs: Vec<_> = {
        let favicons = state.favicons.borrow();
        window
            .tab_list
            .iter()
            .map(|tab_id| {
                let w = state.webviews.get(tab_id).expect("WebView became invalid!");
                let mut title = w.page_title().unwrap_or("New Tab".to_string());
                title.truncate(32);
                tab(
                    *tab_id,
                    window_id,
                    title,
                    favicons.get(tab_id).cloned(),
                    *tab_id == id,
                )
            })
            .collect()
    };
    let tab_strip = scrollable(Row::with_children(tabs).spacing(2))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::hidden(),
        ))
        .width(Length::Fill)
        .height(32);
    column![
        // Menubar
        menu_bar!(
            (
                menubar_button("File"),
                Menu::new(menu_items!(
                    (menubar_list_item("New Tab", MotoMessage::NewTab(window_id))),
                    (menubar_list_item("New Window", MotoMessage::NewWindow)),
                    (menubar_list_item("Quit", MotoMessage::Quit))
                ))
                .width(128)
            ),
            (menubar_button("History"), history_menu),
            (menubar_button("Bookmarks"), bookmarks_menu.width(256)),
            (menubar_button("Help")), // TODO: Help
        )
        .height(24),
        // Spacer
        iced::widget::rule::horizontal(4).style(|theme: &Theme| Style {
            color: theme.palette().background,
            ..iced::widget::rule::default(theme)
        }),
        // Tabs
        row![
            tab_strip,
            button("+").on_press(MotoMessage::NewTab(window_id))
        ],
        // Toolbar
        row![
            // Forward/Back History Buttons
            button("←")
                .on_press_maybe(
                    webview
                        .and_then(|w| w.can_go_back().then(|| MotoMessage::HistoryBack(window_id)))
                )
                .padding([4, 4])
                .height(32),
            button("→")
                .on_press_maybe(webview.and_then(|w| {
                    w.can_go_forward()
                        .then(|| MotoMessage::HistoryForward(window_id))
                }))
                .padding([4, 4])
                .height(32),
            button("🗘")
                .on_press_maybe(webview.and_then(|w| Some(MotoMessage::RefreshTab(w.id()))))
                .padding([4, 4])
                .height(32),
            // Address bar
            text_input("Type URL here...", &window.address_bar.borrow_mut())
                .on_input(move |value| MotoMessage::AddressBarChanged(value, window_id))
                .on_submit(MotoMessage::AddressBarSubmit(window_id)),
            button(if is_bookmarked { "★" } else { "☆" })
                .on_press_maybe(webview.and_then(|w| {
                    w.url().map(|url| {
                        MotoMessage::ToggleBookmark(
                            url.to_string(),
                            w.page_title().unwrap_or("Page".to_string()),
                        )
                    })
                }))
                .padding([4, 4])
                .height(32),
        ]
        .height(32),
        // Servo view
        mouse_area(
            Shader::new(ServoProgram {
                frame: window.frame.clone(),
                viewport_size: window.viewport_size.clone(),
                window_id,
            })
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .interaction(interaction_for_cursor(window.cursor_state.get()))
    ]
    .into()
}

fn subscription(_state: &MotoState) -> Subscription<MotoMessage> {
    Subscription::batch([
        Subscription::run(servo_events),
        iced::event::listen_with(|event, status, window_id| {
            Some(MotoMessage::IcedEvent(event, status, window_id))
        }),
    ])
}

pub(crate) enum MotoServoEvent {
    Wake,
    Gamepad(gilrs::Event, String, GamepadIndex),
}

fn servo_events() -> impl Stream<Item = MotoMessage> {
    iced::stream::channel(16, |mut output: Sender<MotoMessage>| async move {
        let (sender, mut receiver) = mpsc::unbounded::<MotoServoEvent>();

        // Give the application the sender needed to construct Servo.
        if output
            .send(MotoMessage::InstallWaker(sender))
            .await
            .is_err()
        {
            return;
        }

        // Request an initial Servo event-loop iteration.
        if output.send(MotoMessage::ServoWake).await.is_err() {
            return;
        }

        // Forward subsequent Servo wake notifications to Iced.
        while let Some(event) = receiver.next().await {
            let message = match event {
                MotoServoEvent::Wake => MotoMessage::ServoWake,
                MotoServoEvent::Gamepad(event, name, index) => {
                    MotoMessage::Gamepad(event, name, index)
                }
            };
            if output.send(message).await.is_err() {
                break;
            }
        }
    })
}
