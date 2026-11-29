use std::{
    collections::VecDeque,
    sync::{Mutex, RwLock},
};

use chrono::{DateTime, Local};
use tokio::sync::watch;

use crate::{messages::Message, settings::Settings};

pub struct AppState {
    pub settings: watch::Sender<Settings>,
    pub runtime: Mutex<Runtime>,
    pub bank: RwLock<Vec<Message>>,
    pub custom_messages_lock: Mutex<()>,
}

#[derive(Default)]
pub struct Runtime {
    pub next_fire_at: Option<DateTime<Local>>,
    pub recent: VecDeque<String>,
}
