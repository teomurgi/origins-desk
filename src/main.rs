#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod builder;
mod data;
mod filters;
mod history;
mod mcp;
mod ui;

use builder::{Builder, Edit};
use data::Library;
use iced::{Element, Task, Theme, clipboard, widget::scrollable};
use std::{sync::Arc, time::Duration};

fn main() -> iced::Result {
    if std::env::args_os().nth(1).as_deref() == Some("--mcp".as_ref()) {
        if let Err(error) = mcp::serve() {
            eprintln!("Origins Desk MCP: {error:#}");
            std::process::exit(1);
        }
        return Ok(());
    }
    iced::application("Origins Desk", Desk::update, Desk::view)
        .font(include_bytes!("../assets/Montserrat-Regular.ttf").as_slice())
        .font(include_bytes!("../assets/Montserrat-Bold.ttf").as_slice())
        .font(include_bytes!("../assets/Montserrat-ExtraBold.ttf").as_slice())
        .theme(|_| Theme::Dark)
        .window(iced::window::Settings {
            size: (1136., 768.).into(),
            min_size: Some((940., 640.).into()),
            #[cfg(target_os = "linux")]
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: "origins-desk".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .subscription(|_| {
            iced::Subscription::batch([
                iced::time::every(Duration::from_secs(30)).map(|_| Msg::Refresh),
                iced::Subscription::run(mcp::live::listen),
            ])
        })
        .run_with(|| {
            (
                Desk {
                    loading: true,
                    ..Desk::default()
                },
                load(),
            )
        })
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
enum Page {
    #[default]
    Collection,
    Decks,
    Builder,
    Matches,
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
enum CardGroup {
    #[default]
    All,
    Legendary,
    Units,
    Spells,
}

#[derive(Debug, Clone)]
enum Msg {
    Page(Page),
    Search(String),
    Filter(usize),
    Group(CardGroup),
    Sort(filters::Sort),
    Range(filters::Stat, filters::Range),
    ResetCards,
    ToggleLayout,
    Select(usize),
    Card(String),
    CopyDeck(usize),
    Build(Edit),
    Refresh,
    Loaded(Result<Arc<Library>, String>),
    Logging(bool),
    Inspect(tokio::sync::mpsc::Sender<serde_json::Value>),
}

#[derive(Default)]
struct Desk {
    library: Arc<Library>,
    builder: Builder,
    deck_copy: Option<Result<(), String>>,
    page: Page,
    query: String,
    filter: usize,
    group: CardGroup,
    sort: filters::Sort,
    ranges: [filters::Range; 3],
    list_mode: bool,
    selected: usize,
    loading: bool,
    error: Option<String>,
}

fn load() -> Task<Msg> {
    Task::perform(
        async { data::load().map(Arc::new).map_err(|e| format!("{e:#}")) },
        Msg::Loaded,
    )
}

impl Desk {
    fn update(&mut self, msg: Msg) -> Task<Msg> {
        if !matches!(msg, Msg::Refresh | Msg::Inspect(_)) {
            self.deck_copy = None;
        }
        match msg {
            Msg::Inspect(reply) => {
                let _ = reply.try_send(mcp::live::snapshot(self));
                return Task::none();
            }
            Msg::Refresh => {
                if self.loading {
                    return Task::none();
                }
                self.loading = true;
                return load();
            }
            Msg::Loaded(result) => {
                self.loading = false;
                match result {
                    Ok(lib) => {
                        if self.page == Page::Matches
                            && let Some(game) = self.library.games.get(self.selected)
                        {
                            self.selected = lib
                                .games
                                .iter()
                                .position(|g| g.id == game.id)
                                .unwrap_or_default();
                        }
                        self.library = lib;
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
                return Task::none();
            }
            Msg::Logging(on) => {
                match history::set_logging(&self.library.root, on) {
                    Ok(()) => return self.update(Msg::Refresh),
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
                return Task::none();
            }
            Msg::Select(index) => {
                self.selected = index;
                return scrollable::snap_to(
                    scrollable::Id::new("details"),
                    scrollable::RelativeOffset::START,
                );
            }
            Msg::CopyDeck(index) => match self.library.decks[index].game_code(&self.library) {
                Ok(code) => {
                    self.deck_copy = Some(Ok(()));
                    return clipboard::write(code);
                }
                Err(e) => {
                    self.deck_copy = Some(Err(e.to_string()));
                    return Task::none();
                }
            },
            Msg::Build(edit) => {
                let navigation = if matches!(edit, Edit::Fork(_) | Edit::FromRival(_)) {
                    self.update(Msg::Page(Page::Builder))
                } else {
                    Task::none()
                };
                match self.builder.update(edit, &self.library) {
                    Ok(Some(text)) => return clipboard::write(text),
                    Ok(None) => (),
                    Err(e) => self.builder.feedback = Some((false, format!("{e:#}"))),
                }
                return navigation;
            }
            Msg::Page(page) => {
                if page == Page::Builder {
                    self.builder.enter();
                }
                self.group = CardGroup::All;
                if matches!(
                    (self.page, page),
                    (Page::Collection, Page::Builder) | (Page::Builder, Page::Collection)
                ) {
                    self.page = page;
                    return scrollable::snap_to(
                        scrollable::Id::new("details"),
                        scrollable::RelativeOffset::START,
                    );
                }
                self.page = page;
                self.filter = 0;
                self.ranges = Default::default();
                self.query.clear();
            }
            Msg::Group(group) => self.group = group,
            Msg::Sort(order) => self.sort = order,
            Msg::Range(stat, range) => self.ranges[stat as usize] = range,
            Msg::ResetCards => {
                self.group = CardGroup::All;
                self.sort = Default::default();
                self.ranges = Default::default();
                self.query.clear();
                self.filter = 0;
            }
            Msg::Card(name) => {
                self.page = Page::Collection;
                self.filter = 0;
                self.ranges = Default::default();
                self.query = name;
            }
            Msg::ToggleLayout => {
                self.list_mode = !self.list_mode;
                return scrollable::snap_to(
                    scrollable::Id::new("list"),
                    scrollable::RelativeOffset::START,
                );
            }
            Msg::Search(q) => self.query = q,
            Msg::Filter(i) => self.filter = i,
        }
        self.selected = usize::MAX;
        Task::batch(["list", "details"].map(|id| {
            scrollable::snap_to(scrollable::Id::new(id), scrollable::RelativeOffset::START)
        }))
    }

    fn view(&self) -> Element<'_, Msg> {
        ui::view(self)
    }
}
