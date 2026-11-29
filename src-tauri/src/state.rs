use std::{collections::VecDeque, sync::Arc, sync::Mutex};

use chrono::{DateTime, Local};
use tokio::sync::watch;

use crate::{messages::Message, scheduler::ScheduleSettings};

pub struct AppState {
    pub settings: watch::Sender<ScheduleSettings>,
    pub runtime: Mutex<Runtime>,
    pub bank: Arc<Vec<Message>>,
}

#[derive(Default)]
pub struct Runtime {
    pub next_fire_at: Option<DateTime<Local>>,
    pub recent: VecDeque<String>,
}
