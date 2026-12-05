//! Routing — gabung router API + web.

pub mod api;
pub mod web;

use axum::Router;
use tower_http::trace::TraceLayer;

use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    Router::new()
        .merge(api::router())
        .merge(web::router())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
