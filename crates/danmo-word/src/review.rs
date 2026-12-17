//! Word review data (comments and tracked revisions) through BetterOffice.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use docx_edit::session::{EditSessionCore, Host};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordComment {
    pub id: String,
    pub author: String,
    pub date: String,
    pub text: String,
    pub done: bool,
    pub parent_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordRevision {
    pub id: String,
    pub author: String,
    pub date: String,
    pub kind: String,
    pub preview: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordReview {
    pub comments: Vec<WordComment>,
    pub revisions: Vec<WordRevision>,
}

/// Read comments and tracked changes from a DOCX package via BetterOffice's
/// editing session without hand-parsing OOXML.
pub(crate) fn load(bytes: &[u8]) -> WordReview {
    let entropy = Arc::new(AtomicU64::new(1));
    let host = Host::new(
        Arc::new(|| 0),
        {
            let entropy = Arc::clone(&entropy);
            Arc::new(move || entropy.fetch_add(1, Ordering::Relaxed))
        },
        Arc::new(|| 0.0),
    );
    let session = EditSessionCore::new(1, host);
    if session.open_docx(bytes, true, None, None).is_err() {
        return WordReview::default();
    }
    hydrate_comment_metadata(&session, bytes);
    let comments = session
        .list_comments()
        .ok()
        .and_then(|json| parse_comments(&json))
        .unwrap_or_default();
    let revisions = session
        .list_revisions()
        .ok()
        .and_then(|json| parse_revisions(&json))
        .unwrap_or_default();
    WordReview {
        comments,
        revisions,
    }
}

pub(crate) fn comment_id_string(id: f64) -> String {
    if (id - id.round()).abs() < 1e-9 {
        (id.round() as i64).to_string()
    } else {
        format!("{id}")
    }
}

/// The edit session seeds comment anchors with placeholder metadata; hydrate
/// author, date, resolved state and body from the parsed document model.
fn hydrate_comment_metadata(session: &EditSessionCore, bytes: &[u8]) {
    let Ok(document) = betteroffice_docx::Document::open(bytes) else {
        return;
    };
    let Some(comments) = document.body().comments.as_ref() else {
        return;
    };
    for comment in comments {
        let id = comment_id_string(comment.id);
        let body = comment
            .content
            .iter()
            .map(betteroffice_docx::get_paragraph_text)
            .collect::<Vec<_>>()
            .join(
                "
",
            );
        let patch = serde_json::json!({
            "author": comment.author,
            "date": comment.date.clone().unwrap_or_default(),
            "done": comment.done.unwrap_or(false),
            "parentId": comment.parent_id.map(comment_id_string),
            "body": body,
        });
        let _ = session.seed_comment_metadata_json(&id, &patch.to_string());
    }
}

pub fn revision_kind_label(kind: &str) -> &'static str {
    match kind {
        "insertion" => "插入",
        "deletion" => "删除",
        "pPrIns" => "段落标记插入",
        "pPrDel" => "段落标记删除",
        "pPrChange" => "段落属性更改",
        "rPrChange" => "字符属性更改",
        "trIns" => "表格行插入",
        "trDel" => "表格行删除",
        "tableIns" => "表格插入",
        "tableDel" => "表格删除",
        _ => "修订",
    }
}

fn parse_comments(json: &str) -> Option<Vec<WordComment>> {
    let items: Vec<Value> = serde_json::from_str(json).ok()?;
    Some(
        items
            .into_iter()
            .filter_map(|item| {
                let id = item.get("id")?.as_str()?.to_owned();
                let body = item.get("body").map(comment_body_text).unwrap_or_default();
                Some(WordComment {
                    id,
                    author: item
                        .get("author")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    date: item
                        .get("date")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    text: body,
                    done: item.get("done").and_then(Value::as_bool).unwrap_or(false),
                    parent_id: item
                        .get("parentId")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                })
            })
            .collect(),
    )
}

fn parse_revisions(json: &str) -> Option<Vec<WordRevision>> {
    let items: Vec<Value> = serde_json::from_str(json).ok()?;
    Some(
        items
            .into_iter()
            .filter_map(|item| {
                let id = item.get("revisionId")?.as_str()?.to_owned();
                Some(WordRevision {
                    id,
                    author: item
                        .get("author")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    date: item
                        .get("date")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    kind: item
                        .get("kind")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown")
                        .to_owned(),
                    preview: item
                        .get("preview")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                })
            })
            .collect(),
    )
}

fn comment_body_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(comment_body_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        Value::Object(map) => {
            if let Some(text) = map.get("text").and_then(Value::as_str) {
                return text.to_owned();
            }
            map.values()
                .map(comment_body_text)
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_comments_and_body_shapes() {
        let comments = parse_comments(
            r#"[{"id":"1","author":"Ada","date":"2026-01-02","done":false,"body":{"text":"请补充标题"}},{"id":"2","author":"Bob","date":"","done":true,"body":"已确认"}]"#,
        )
        .expect("comments");
        assert_eq!(comments.len(), 2);
        assert_eq!(comments[0].author, "Ada");
        assert_eq!(comments[0].text, "请补充标题");
        assert!(!comments[0].done);
        assert_eq!(comments[1].text, "已确认");
        assert!(comments[1].done);
    }

    #[test]
    fn parses_revisions_and_labels() {
        let revisions = parse_revisions(
            r#"[{"revisionId":"r1","author":"Ada","date":"2026-01-02","kind":"insertion","story":"body","preview":"新增文字"},{"revisionId":"r2","kind":"deletion","preview":""}]"#,
        )
        .expect("revisions");
        assert_eq!(revisions.len(), 2);
        assert_eq!(revisions[0].id, "r1");
        assert_eq!(revisions[0].preview, "新增文字");
        assert_eq!(revision_kind_label(&revisions[0].kind), "插入");
        assert_eq!(revision_kind_label(&revisions[1].kind), "删除");
        assert_eq!(revision_kind_label("unknown"), "修订");
    }
}
