//! The other end of the Chrome extension: Chrome starts this binary, sends one JSON message and reads one answer.
//! Each message follows its length, on 4 bytes in the order of the machine.

use anyhow::{Result, bail};
use brain_core::{Item, NewLink, Store};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{Read, Write};

const MAX_MESSAGE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Message {
    /// What the popup shows when it opens.
    Look { url: String },
    Save {
        url: String,
        title: String,
        board_id: Option<String>,
        comment: String,
        selection: String,
        text: String,
        private: bool,
    },
}

/// Chrome gives the address of the extension as the first argument.
pub fn is_caller(argument: Option<String>) -> bool {
    argument.is_some_and(|argument| argument.starts_with("chrome-extension://"))
}

pub fn answer_one(store: &Store, input: &mut impl Read, output: &mut impl Write) -> Result<()> {
    let answer = match read_message(input).and_then(|message| handle(store, message)) {
        Ok(answer) => answer,
        Err(error) => json!({ "error": error.to_string() }),
    };
    let bytes = serde_json::to_vec(&answer)?;
    output.write_all(&u32::try_from(bytes.len())?.to_ne_bytes())?;
    output.write_all(&bytes)?;
    Ok(output.flush()?)
}

fn read_message(input: &mut impl Read) -> Result<Message> {
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_ne_bytes(length) as usize;
    if length > MAX_MESSAGE_BYTES {
        bail!("page trop lourde");
    }
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn handle(store: &Store, message: Message) -> Result<Value> {
    match message {
        Message::Look { url } => {
            let boards: Vec<Value> = store
                .board_paths()?
                .into_iter()
                .map(|(id, path)| json!({ "id": id, "name": path.join(" / ") }))
                .collect();
            let saved = store.find_link(&url)?.map(|item| describe(store, &item)).transpose()?;
            Ok(json!({ "boards": boards, "saved": saved }))
        }
        Message::Save { url, title, board_id, comment, selection, text, private } => {
            let (item, created) = store.save_link(&NewLink {
                url: &url,
                title: &title,
                board_id: board_id.as_deref(),
                comment: &comment,
                selection: &selection,
                text: &text,
                private,
            })?;
            Ok(json!({ "saved": describe(store, &item)?, "created": created }))
        }
    }
}

fn describe(store: &Store, item: &Item) -> Result<Value> {
    let board = store.list_boards()?.into_iter().find(|board| Some(&board.id) == item.board_id.as_ref());
    Ok(json!({ "title": item.title, "board": board.map(|board| board.name) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchange(store: &Store, message: &[u8]) -> Value {
        let mut input = (message.len() as u32).to_ne_bytes().to_vec();
        input.extend_from_slice(message);
        let mut output = Vec::new();
        answer_one(store, &mut input.as_slice(), &mut output).unwrap();
        let (length, body) = output.split_at(4);
        assert_eq!(u32::from_ne_bytes(length.try_into().unwrap()) as usize, body.len());
        serde_json::from_slice(body).unwrap()
    }

    #[test]
    fn a_page_is_looked_up_then_saved() {
        let store = Store::open_in_memory().unwrap();
        let look = br#"{"action":"look","url":"https://a.fr/"}"#;
        assert_eq!(exchange(&store, look), json!({ "boards": [], "saved": null }));

        let save = r#"{"action":"save","url":"https://a.fr/","title":"Été","board_id":null,"comment":"","selection":"","text":"Texte","private":true}"#;
        let saved = json!({ "title": "Été", "board": "Liens" });
        assert_eq!(exchange(&store, save.as_bytes()), json!({ "saved": saved, "created": true }));
        assert_eq!(exchange(&store, save.as_bytes())["created"], false);
        assert_eq!(exchange(&store, look)["saved"], saved);
        assert!(store.list_items(None).unwrap()[0].private);
    }

    #[test]
    fn a_bad_message_gets_an_error() {
        let store = Store::open_in_memory().unwrap();
        for message in ["", "{}", r#"{"action":"delete"}"#, r#"{"action":"look","url":"javascript:1"}"#] {
            assert!(exchange(&store, message.as_bytes())["error"].is_string(), "{message}");
        }
    }

    #[test]
    fn only_an_extension_changes_the_mode() {
        assert!(is_caller(Some("chrome-extension://abc/".into())));
        assert!(!is_caller(None) && !is_caller(Some("--help".into())));
    }
}
