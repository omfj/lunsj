use std::net::{Ipv4Addr, SocketAddr};

use axum::Router;
use axum::routing::{get, post};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use self::config::Config;
use self::state::AppState;

mod api;
mod config;
mod db;
mod domain;
mod izy;
mod route;
mod state;
mod view;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_init();

    let config = Config::from_env();

    let pool = db::connect(&config.database_url).await;
    let state = AppState::new(pool, config.izy_building_id.clone());

    if let Some(izy_client) = state.izy_client.clone() {
        tokio::spawn(izy::sync_forever(state.clone(), izy_client));
    } else {
        tracing::info!("IZY_BUILDING_ID is not set, so the menu won't be synced");
    }

    let app: Router = Router::new()
        .route("/", get(route::home))
        .route("/lunch", post(route::create_lunch))
        .route("/lunch/{id}", post(route::update_lunch))
        .route("/lunch/{id}/edit", get(route::edit_lunch))
        .route("/lunch/{id}/delete", post(route::delete_lunch))
        .route("/dishes/refresh", post(route::refresh_dishes))
        .route("/api/lunches/week", get(api::lunches_week))
        .with_state(state);

    let address = SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!("Server running on http://{}", address);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

/// Sets up the tracing subscriber for logging.
fn tracing_init() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "lunsj=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
}

/// Waits for the platform's termination signal so the server can shut down gracefully.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
