use super::query;
use crate::{Desk, Msg, Page, data, ui};
use anyhow::{Context, Result, ensure};
use iced::futures::{SinkExt, Stream};
use serde_json::{Value, json};
use std::{
    fs,
    io::ErrorKind,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::PathBuf,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    sync::mpsc,
    time::timeout,
};

// Only the desktop process knows the unsaved draft and current selection.
// A connection can read one snapshot; no bytes from the client are interpreted.
fn directory() -> Result<PathBuf> {
    Ok(data::app_support()?.join("Origins Desk/mcp"))
}

fn bind() -> Result<UnixListener> {
    let dir = directory()?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let meta = dir.symlink_metadata()?;
    ensure!(
        meta.is_dir() && meta.permissions().mode() & 0o077 == 0,
        "MCP needs a private directory"
    );
    let path = dir.join("view.sock");
    match UnixListener::bind(&path) {
        Err(e)
            if e.kind() == ErrorKind::AddrInUse
                && std::os::unix::net::UnixStream::connect(&path)
                    .is_err_and(|e| e.kind() == ErrorKind::ConnectionRefused) =>
        {
            fs::remove_file(&path)?;
            Ok(UnixListener::bind(path)?)
        }
        other => Ok(other?),
    }
}

pub(crate) fn listen() -> impl Stream<Item = Msg> {
    iced::stream::channel(1, |mut out| async move {
        let listener = match bind() {
            Ok(listener) => listener,
            Err(e) => {
                eprintln!("Live Origins Desk context unavailable: {e:#}");
                return;
            }
        };
        while let Ok((mut client, _)) = listener.accept().await {
            let (send, mut receive) = mpsc::channel(1);
            if out.send(Msg::Inspect(send)).await.is_err() {
                break;
            }
            if let Some(view) = receive.recv().await {
                let bytes = view.to_string();
                let _ = timeout(Duration::from_secs(1), client.write_all(bytes.as_bytes())).await;
            }
        }
    })
}

pub(super) async fn read() -> Result<Value> {
    let path = directory()?.join("view.sock");
    timeout(Duration::from_secs(3), async {
        let mut client = UnixStream::connect(path).await.context("Open the updated Origins Desk app to inspect the live view. Saved data is available without it.")?;
        let mut bytes = vec![];
        client.read_to_end(&mut bytes).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }).await.context("Origins Desk did not respond")?
}

pub(crate) fn snapshot(app: &Desk) -> Value {
    let lib = &app.library;
    let (total, selected) = ui::selection(app);
    let mut view = json!({"page":match app.page {Page::Collection=>"Cards",Page::Decks=>"Decks",Page::Builder=>"Builder",Page::Matches=>"Matches"},
        "query":app.query,"total":total,"loading":app.loading,"library_error":app.error.is_some(),
        "draft_id":app.builder.current().map(|d|format!("draft:{}",d.id())),"unsaved":app.builder.dirty(),
        "draft":query::deck(lib,&app.builder.draft)});
    match app.page {
        Page::Collection | Page::Builder => {
            view["selected_card_key"] = json!(selected.map(|i| &lib.cards[i].key));
            let ownership = ["all", "owned", "missing", "multiple variants"][app.filter];
            view["layout"] = Value::from(
                if app.list_mode || !lib.cards.iter().any(|c| c.art.is_some()) {
                    "list"
                } else {
                    "gallery"
                },
            );
            view["filters"] = json!({"ownership":ownership,
                "group":format!("{:?}",app.group),"sort":app.sort.to_string(),
                "ranges":crate::filters::Stat::ALL.map(|s| {let r=app.ranges[s as usize];json!({"stat":s.label(),"min":r.min,"max":r.max})})});
        }
        Page::Decks => {
            view["selected_deck_id"] = json!(selected.map(|i| query::deck_id(&lib.decks[i])))
        }
        Page::Matches => {
            view["selected_match_id"] = json!(selected.map(|i| &lib.games[i].id));
            view["queue"] = Value::from(["All", "Ranked", "Casual"][app.filter]);
        }
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{builder::Edit, history::Game};

    #[test]
    fn live_context_follows_filtered_selection_and_unsaved_draft() {
        let mut app = Desk {
            library: std::sync::Arc::new(data::Library {
                games: ["Casual", "Ranked"]
                    .map(|queue| Game {
                        queue: queue.into(),
                        id: format!("{queue}-game"),
                        ..Default::default()
                    })
                    .into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let _ = app.update(Msg::Build(Edit::Name("Work in progress".into())));
        let _ = app.update(Msg::Page(Page::Matches));
        let _ = app.update(Msg::Filter(1));
        let view = snapshot(&app);
        assert_eq!(view["selected_match_id"], "Ranked-game");
        assert_eq!(view["unsaved"], true);
        assert_eq!(view["draft"]["name"], "Work in progress");
        let _ = app.update(Msg::Search("no results".into()));
        assert!(snapshot(&app)["selected_match_id"].is_null());
    }
}
