use std::sync::Arc;
use crate::session::SessionManager;
use crate::room::RoomManager;

/// Global server state
pub struct ServerState {
    /// Session manager
    pub sessions: Arc<SessionManager>,
    /// Room manager
    pub rooms: Arc<RoomManager>,
}

impl ServerState {
    /// Create a new server state
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(SessionManager::new()),
            rooms: Arc::new(RoomManager::new()),
        }
    }
}

impl Default for ServerState {
    fn default() -> Self {
        Self::new()
    }
}
