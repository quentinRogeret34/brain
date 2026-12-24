use super::{Store, now_ms};
use anyhow::{Result, bail};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Drawing {
    pub id: String,
    pub title: String,
    pub scene: String,
    pub svg: String,
    pub updated_at: i64,
}

impl Drawing {
    /// Text typed into the drawing (Excalidraw text elements), for search and agents.
    pub fn text(&self) -> String {
        let scene: serde_json::Value = serde_json::from_str(&self.scene).unwrap_or_default();
        scene["elements"]
            .as_array()
            .map(|elements| {
                elements
                    .iter()
                    .filter(|e| e["type"] == "text" && e["isDeleted"] != true)
                    .filter_map(|e| e["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    }
}

impl Store {
    pub fn create_drawing(&self, title: &str) -> Result<Drawing> {
        let now = now_ms();
        let drawing = Drawing {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            scene: r#"{"elements":[],"files":{}}"#.into(),
            svg: String::new(),
            updated_at: now,
        };
        self.conn.execute(
            "INSERT INTO drawings (id, title, scene, svg, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![drawing.id, drawing.title, drawing.scene, drawing.svg, now],
        )?;
        Ok(drawing)
    }

    pub fn get_drawing(&self, id: &str) -> Result<Option<Drawing>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, title, scene, svg, updated_at FROM drawings WHERE id = ?1",
                [id],
                |row| {
                    Ok(Drawing {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        scene: row.get(2)?,
                        svg: row.get(3)?,
                        updated_at: row.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn save_drawing(&self, id: &str, title: &str, scene: &str, svg: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE drawings SET title = ?2, scene = ?3, svg = ?4, updated_at = MAX(updated_at + 1, ?5) WHERE id = ?1",
            params![id, title, scene, svg, now_ms()],
        )?;
        if changed == 0 {
            bail!("dessin introuvable : {id}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_roundtrip_and_expose_their_text() {
        let store = Store::open_in_memory().unwrap();
        let drawing = store.create_drawing("Schéma").unwrap();
        let scene = r#"{"elements":[{"type":"text","text":"Serveur"},{"type":"rectangle"},{"type":"text","text":"Base","isDeleted":true}],"files":{}}"#;
        store.save_drawing(&drawing.id, "Archi", scene, "<svg/>").unwrap();
        let saved = store.get_drawing(&drawing.id).unwrap().unwrap();
        assert_eq!(saved.title, "Archi");
        assert_eq!(saved.text(), "Serveur");
        assert!(store.save_drawing("nope", "", "{}", "").is_err());
    }
}
