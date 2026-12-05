//! Bookmark — lokal saja (tidak ada endpoint tulis MangaDex).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub user_id: String,
    /// ID manga MangaDex (UUID).
    pub manga_id: String,
    pub created_at: String,
}

/// Body POST /api/bookmarks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBookmarkRequest {
    pub manga_id: String,
}
