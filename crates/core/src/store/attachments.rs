use super::{Store, now_ms};
use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
const REFERENCE: &str = "attachment:";
const ID_LENGTH: usize = 32;
const UNUSED_AFTER_MS: i64 = 24 * 60 * 60 * 1000;

/// An image, PDF, sound or video that a note shows with `![name](attachment:id)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub id: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// An attachment inside a backup file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BackupFile {
    pub id: String,
    pub data: String,
}

/// Comes from the content: a file never changes, and two devices give it the same id.
fn attachment_id(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))[..ID_LENGTH].to_string()
}

/// Read from the content, since the name and the announced type can lie.
fn file_type(data: &[u8]) -> Option<&'static str> {
    Some(match data {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => "audio/wav",
        [b'%', b'P', b'D', b'F', ..] => "application/pdf",
        [b'I', b'D', b'3', ..] | [0xff, 0xfb | 0xf3 | 0xf2, ..] => "audio/mpeg",
        [_, _, _, _, b'f', b't', b'y', b'p', a, b, c, d, ..] => match &[*a, *b, *c, *d] {
            b"heic" | b"heix" | b"mif1" => "image/heic",
            b"avif" => "image/avif",
            b"M4A " => "audio/mp4",
            b"qt  " => "video/quicktime",
            _ => "video/mp4",
        },
        _ => return None,
    })
}

/// The attachments that a text refers to.
pub fn attachment_ids(text: &str) -> BTreeSet<String> {
    text.split(REFERENCE)
        .skip(1)
        .filter_map(|rest| rest.get(..ID_LENGTH))
        .filter(|id| id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .map(String::from)
        .collect()
}

/// `![name](attachment:id)`, or a plain link for what is not an image.
pub fn attachment_markdown(name: &str, attachment: &Attachment) -> String {
    let name = name.replace(['[', ']', '(', ')', '\n'], " ");
    let name = if name.trim().is_empty() { "Fichier" } else { name.trim() };
    let mark = if attachment.mime.starts_with("image/") { "!" } else { "" };
    format!("{mark}[{name}]({REFERENCE}{})", attachment.id)
}

impl Store {
    pub fn add_attachment(&self, data: Vec<u8>) -> Result<Attachment> {
        if data.len() > MAX_ATTACHMENT_BYTES {
            bail!("fichier trop lourd : {} Mo maximum", MAX_ATTACHMENT_BYTES / 1024 / 1024);
        }
        let mime = file_type(&data)
            .context("format non pris en charge : image (PNG, JPEG, GIF, WebP, HEIC, AVIF), PDF, son (MP3, M4A, WAV) ou vidéo (MP4, MOV)")?;
        let id = attachment_id(&data);
        self.conn.execute(
            "INSERT OR IGNORE INTO attachments (id, mime, data, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![id, mime, data, now_ms()],
        )?;
        Ok(Attachment { id, mime: mime.into(), data })
    }

    /// Keeps a file that comes from another device or a backup, if it is the one the notes refer to.
    pub fn restore_attachment(&self, id: &str, data: Vec<u8>) -> Result<()> {
        if attachment_id(&data) != id {
            bail!("fichier abîmé : {id}");
        }
        self.add_attachment(data).map(|_| ())
    }

    pub fn attachment(&self, id: &str) -> Result<Option<Attachment>> {
        Ok(self
            .conn
            .query_row("SELECT id, mime, data FROM attachments WHERE id = ?1", [id], |row| {
                Ok(Attachment { id: row.get(0)?, mime: row.get(1)?, data: row.get(2)? })
            })
            .optional()?)
    }

    /// The attachments of the notes that `target`, a sync storage, does not have yet.
    pub fn unsent_attachments(&self, target: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT id FROM attachments WHERE sent_to IS NOT ?1
             AND EXISTS (SELECT 1 FROM items WHERE instr(items.body, attachments.id)) ORDER BY id",
        )?;
        Ok(stmt.query_map([target], |row| row.get(0))?.collect::<Result<_, _>>()?)
    }

    pub fn mark_attachment_sent(&self, id: &str, target: &str) -> Result<()> {
        self.conn.execute("UPDATE attachments SET sent_to = ?2 WHERE id = ?1", params![id, target])?;
        Ok(())
    }

    /// The attachments that the notes refer to and that this device does not have.
    pub fn missing_attachments(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT body FROM items WHERE instr(body, ?1)")?;
        let mut missing = BTreeSet::new();
        for body in stmt.query_map([REFERENCE], |row| row.get::<_, String>(0))? {
            missing.extend(attachment_ids(&body?));
        }
        let mut found = Vec::new();
        for id in missing {
            if !self.conn.query_row("SELECT EXISTS (SELECT 1 FROM attachments WHERE id = ?1)", [&id], |row| row.get(0))? {
                found.push(id);
            }
        }
        Ok(found)
    }

    /// Deletes the files that no note, trashed note or revision uses. A recent one may belong to a text not saved yet.
    pub fn delete_unused_attachments(&self) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM attachments WHERE created_at < ?1
             AND NOT EXISTS (SELECT 1 FROM items WHERE instr(items.body, attachments.id))
             AND NOT EXISTS (SELECT 1 FROM note_revisions WHERE instr(note_revisions.body, attachments.id))",
            [now_ms() - UNUSED_AFTER_MS],
        )?)
    }

    pub(super) fn backup_files(&self) -> Result<Vec<BackupFile>> {
        let mut stmt = self.conn.prepare("SELECT id, data FROM attachments ORDER BY id")?;
        Ok(stmt
            .query_map([], |row| {
                Ok(BackupFile { id: row.get(0)?, data: STANDARD.encode(row.get::<_, Vec<u8>>(1)?) })
            })?
            .collect::<Result<_, _>>()?)
    }

    pub(super) fn restore_backup_files(&self, files: &[BackupFile]) -> Result<()> {
        for file in files {
            self.restore_attachment(&file.id, STANDARD.decode(&file.data)?)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n first";
    const PDF: &[u8] = b"%PDF-1.7";

    #[test]
    fn the_type_comes_from_the_content() {
        assert_eq!(file_type(PNG), Some("image/png"));
        assert_eq!(file_type(PDF), Some("application/pdf"));
        assert_eq!(file_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(file_type(b"\0\0\0\x18ftypheic\0\0"), Some("image/heic"));
        assert_eq!(file_type(b"\0\0\0\x18ftypisom\0\0"), Some("video/mp4"));
        for refused in [&b"#!/bin/sh"[..], b"<svg onload=x>", b"MZ", b""] {
            assert_eq!(file_type(refused), None);
        }
    }

    #[test]
    fn a_file_is_kept_once_and_written_as_markdown() {
        let store = Store::open_in_memory().unwrap();
        let image = store.add_attachment(PNG.to_vec()).unwrap();
        assert_eq!(store.add_attachment(PNG.to_vec()).unwrap().id, image.id);
        assert_eq!(store.attachment(&image.id).unwrap().unwrap(), image);
        assert_eq!(attachment_markdown("vue [1].png", &image), format!("![vue  1 .png](attachment:{})", image.id));
        let pdf = store.add_attachment(PDF.to_vec()).unwrap();
        let link = attachment_markdown("", &pdf);
        assert_eq!(link, format!("[Fichier](attachment:{})", pdf.id));
        assert_eq!(attachment_ids(&format!("{link} attachment:court attachment:é")), BTreeSet::from([pdf.id]));

        assert!(store.add_attachment(b"texte".to_vec()).is_err());
        let mut heavy = PNG.to_vec();
        heavy.resize(MAX_ATTACHMENT_BYTES + 1, 0);
        assert!(store.add_attachment(heavy).is_err());
    }

    #[test]
    fn a_device_knows_what_to_send_and_what_to_fetch() {
        let (mac, phone) = (Store::open_in_memory().unwrap(), Store::open_in_memory().unwrap());
        let image = mac.add_attachment(PNG.to_vec()).unwrap();
        assert!(mac.unsent_attachments("drive").unwrap().is_empty(), "no note uses it");
        let body = attachment_markdown("photo", &image);
        mac.create_note("Photo", &body, None).unwrap();
        assert_eq!(mac.unsent_attachments("drive").unwrap(), std::slice::from_ref(&image.id));
        mac.mark_attachment_sent(&image.id, "drive").unwrap();
        assert!(mac.unsent_attachments("drive").unwrap().is_empty());
        assert_eq!(mac.unsent_attachments("s3").unwrap(), std::slice::from_ref(&image.id));

        phone.merge_snapshot(&mac.export_snapshot("mac").unwrap(), 0).unwrap();
        assert_eq!(phone.missing_attachments().unwrap(), std::slice::from_ref(&image.id));
        assert!(phone.restore_attachment(&image.id, PDF.to_vec()).is_err());
        phone.restore_attachment(&image.id, PNG.to_vec()).unwrap();
        assert!(phone.missing_attachments().unwrap().is_empty());
    }

    #[test]
    fn a_backup_holds_the_files_and_a_sync_does_not() {
        let store = Store::open_in_memory().unwrap();
        let image = store.add_attachment(PNG.to_vec()).unwrap();
        assert!(!serde_json::to_string(&store.export_snapshot("mac").unwrap()).unwrap().contains("files"));
        let other = Store::open_in_memory().unwrap();
        other.import_backup(&store.export_backup("mac").unwrap()).unwrap();
        assert_eq!(other.attachment(&image.id).unwrap().unwrap(), image);
    }

    #[test]
    fn only_old_files_that_nothing_uses_are_deleted() {
        let store = Store::open_in_memory().unwrap();
        let used = store.add_attachment(PNG.to_vec()).unwrap();
        let unused = store.add_attachment(PDF.to_vec()).unwrap();
        store.create_note("Photo", &attachment_markdown("photo", &used), None).unwrap();
        assert_eq!(store.delete_unused_attachments().unwrap(), 0);
        store.conn.execute("UPDATE attachments SET created_at = 0", []).unwrap();
        assert_eq!(store.delete_unused_attachments().unwrap(), 1);
        assert!(store.attachment(&unused.id).unwrap().is_none());
        assert!(store.attachment(&used.id).unwrap().is_some());
    }
}
