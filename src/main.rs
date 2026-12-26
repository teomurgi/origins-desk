#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod artwork;
mod builder;
mod data;
mod filters;
mod history;
mod macos_access;
mod mcp;
mod sample;
mod ui;
mod update;

use builder::{Builder, Edit};
use data::Library;
use iced::{Element, Task, Theme, clipboard, widget::scrollable};
use std::{collections::HashSet, sync::Arc, time::Duration};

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
        .default_font(iced::Font::with_name("Montserrat"))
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
                iced::time::every(Duration::from_secs(30)).map(|_| Msg::AutoRefresh),
                iced::Subscription::run(mcp::live::listen),
            ])
        })
        .run_with(|| {
            #[cfg(feature = "app-store")]
            let startup = load();
            #[cfg(not(feature = "app-store"))]
            let startup = Task::batch([load(), Task::perform(update::check(), Msg::UpdateChecked)]);
            (
                Desk {
                    loading: true,
                    ..Desk::default()
                },
                startup,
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
    AutoRefresh,
    PickFolder,
    LoadSample,
    Loaded(Result<Arc<Library>, String>),
    Art(artwork::Event),
    RetryArt,
    #[cfg_attr(feature = "app-store", allow(dead_code))]
    UpdateChecked(Option<update::Release>),
    ShowUpdate,
    DismissUpdate,
    SkipUpdate,
    OpenDownload,
    Logging(bool),
    ShowReveals(bool),
    EventType(Option<String>),
    EventRound(Option<u64>),
    EventDetails(usize),
    Inspect(tokio::sync::mpsc::Sender<serde_json::Value>),
}

#[derive(Default)]
struct ArtSync {
    active: bool,
    done: usize,
    total: usize,
    failed: usize,
    attempted: HashSet<String>,
}

#[derive(Default)]
struct Desk {
    library: Arc<Library>,
    builder: Builder,
    art_sync: ArtSync,
    update: Option<update::Release>,
    show_update: bool,
    deck_copy: Option<Result<(), String>>,
    page: Page,
    query: String,
    filter: usize,
    group: CardGroup,
    sort: filters::Sort,
    ranges: [filters::Range; 3],
    list_mode: bool,
    reveals_only: bool,
    event_type: Option<String>,
    event_round: Option<u64>,
    expanded_event: Option<usize>,
    selected: usize,
    loading: bool,
    demo: bool,
    error: Option<String>,
}

fn load() -> Task<Msg> {
    Task::perform(
        async { data::load().map(Arc::new).map_err(|e| format!("{e:#}")) },
        Msg::Loaded,
    )
}

impl Desk {
    fn sync_artwork(&mut self) -> Task<Msg> {
        if self.art_sync.active || self.demo {
            return Task::none();
        }
        let keys: Vec<String> = self
            .library
            .cards
            .iter()
            .filter(|c| {
                (c.art.is_none() || c.portrait.is_none())
                    && artwork::is_art_key(&c.key)
                    && !self.art_sync.attempted.contains(&c.key)
            })
            .map(|c| c.key.clone())
            .collect();
        if keys.is_empty() {
            return Task::none();
        }
        let Ok(cache) = data::artwork_dir() else {
            return Task::none();
        };
        for key in &keys {
            self.art_sync.attempted.insert(key.clone());
        }
        self.art_sync.active = true;
        self.art_sync.done = 0;
        self.art_sync.total = keys.len();
        self.art_sync.failed = 0;
        Task::run(artwork::sync(cache, keys), Msg::Art)
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        if !matches!(
            msg,
            Msg::Refresh
                | Msg::AutoRefresh
                | Msg::Art(_)
                | Msg::RetryArt
                | Msg::UpdateChecked(_)
                | Msg::ShowUpdate
                | Msg::DismissUpdate
                | Msg::SkipUpdate
                | Msg::OpenDownload
                | Msg::Inspect(_)
        ) {
            self.deck_copy = None;
        }
        match msg {
            Msg::Inspect(reply) => {
                let _ = reply.try_send(mcp::live::snapshot(self));
                return Task::none();
            }
            Msg::Refresh => {
                self.art_sync.attempted.clear();
                if self.loading {
                    return Task::none();
                }
                self.demo = false;
                self.loading = true;
                return load();
            }
            Msg::AutoRefresh => {
                if self.loading || self.demo {
                    return Task::none();
                }
                self.loading = true;
                return load();
            }
            Msg::PickFolder => {
                match macos_access::pick_game_folder() {
                    Ok(Some(_)) => {
                        self.art_sync.attempted.clear();
                        self.demo = false;
                        self.error = None;
                        self.loading = true;
                        return load();
                    }
                    Ok(None) => {}
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
                return Task::none();
            }
            Msg::LoadSample => {
                self.demo = true;
                self.loading = false;
                self.error = None;
                self.art_sync = ArtSync::default();
                self.library = Arc::new(sample::library());
                self.selected = 0;
                self.event_round = None;
                self.expanded_event = None;
                return Task::none();
            }
            Msg::Loaded(result) => {
                self.loading = false;
                match result {
                    Ok(lib) => {
                        self.demo = false;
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
                        if !self.art_sync.active
                            && self
                                .library
                                .cards
                                .iter()
                                .all(|c| c.art.is_some() && c.portrait.is_some())
                        {
                            self.art_sync.failed = 0;
                        }
                        return self.sync_artwork();
                    }
                    Err(e) => self.error = Some(e),
                }
                return Task::none();
            }
            Msg::Art(event) => {
                match event {
                    artwork::Event::Ready { key, art, portrait } => {
                        self.art_sync.done += 1;
                        if let Some(card) = Arc::make_mut(&mut self.library)
                            .cards
                            .iter_mut()
                            .find(|c| c.key == key)
                        {
                            card.art = Some(art);
                            card.portrait = Some(portrait);
                        }
                    }
                    artwork::Event::Failed => {
                        self.art_sync.done += 1;
                        self.art_sync.failed += 1;
                    }
                    artwork::Event::Done => {
                        self.art_sync.active = false;
                        return self.sync_artwork();
                    }
                }
                return Task::none();
            }
            Msg::RetryArt => {
                self.art_sync.attempted.clear();
                self.art_sync.failed = 0;
                return self.sync_artwork();
            }
            Msg::UpdateChecked(release) => {
                if let Some(release) = release {
                    self.update = Some(release);
                    self.show_update = true;
                }
                return Task::none();
            }
            Msg::ShowUpdate => {
                if self.update.is_some() {
                    self.show_update = true;
                }
                return Task::none();
            }
            Msg::DismissUpdate => {
                self.show_update = false;
                return Task::none();
            }
            Msg::SkipUpdate => {
                if let Some(release) = self.update.take() {
                    let _ = update::skip_version(&release.version);
                }
                self.show_update = false;
                return Task::none();
            }
            Msg::OpenDownload => {
                self.show_update = false;
                if update::open_download_page().is_err() {
                    return clipboard::write(update::DOWNLOAD_URL.to_owned());
                }
                return Task::none();
            }
            Msg::Logging(on) => {
                if self.demo {
                    return Task::none();
                }
                match history::set_logging(&self.library.root, on) {
                    Ok(()) => return self.update(Msg::Refresh),
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
                return Task::none();
            }
            Msg::Select(index) => {
                self.selected = index;
                self.event_round = None;
                return self.reset_details();
            }
            Msg::ShowReveals(on) => {
                self.reveals_only = on;
                return self.reset_details();
            }
            Msg::EventType(kind) => {
                self.event_type = kind;
                return self.reset_details();
            }
            Msg::EventRound(round) => {
                self.event_round = round;
                return self.reset_details();
            }
            Msg::EventDetails(index) => {
                self.expanded_event = (self.expanded_event != Some(index)).then_some(index);
                return Task::none();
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
        self.event_round = None;
        self.expanded_event = None;
        Task::batch(["list", "details"].map(|id| {
            scrollable::snap_to(scrollable::Id::new(id), scrollable::RelativeOffset::START)
        }))
    }

    fn reset_details(&mut self) -> Task<Msg> {
        self.expanded_event = None;
        scrollable::snap_to(
            scrollable::Id::new("details"),
            scrollable::RelativeOffset::START,
        )
    }

    fn view(&self) -> Element<'_, Msg> {
        ui::view(self)
    }
}
