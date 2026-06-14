use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::{RwLock, mpsc};
use uuid::Uuid;
use dashmap::DashMap;
use anyhow::Result;
use rsphira_mp_common::protocol::S2CMessage;

/// Session state
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionState {
    /// Connected but not authenticated
    Connected,
    /// Authenticated with user info
    Authenticated,
    /// In a room
    InRoom { room_id: String },
    /// Suspended (can reconnect within timeout)
    Suspended { since: Instant },
}

/// User information from authentication
#[derive(Debug, Clone)]
pub struct UserInfo {
    pub user_id: String,
    pub nickname: String,
}

/// Session representing a client connection
pub struct Session {
    /// Unique session ID
    pub id: Uuid,
    /// Socket address
    pub addr: SocketAddr,
    /// User information (if authenticated)
    pub user: RwLock<Option<UserInfo>>,
    /// Current state
    pub state: RwLock<SessionState>,
    /// Last ping timestamp
    pub last_ping: RwLock<Instant>,
    /// Session creation time
    pub created_at: Instant,
    /// Message sender (for sending messages to this session)
    pub message_tx: Option<mpsc::UnboundedSender<S2CMessage>>,
}

impl Session {
    /// Create a new session
    pub fn new(addr: SocketAddr) -> Self {
        Self {
            id: Uuid::new_v4(),
            addr,
            user: RwLock::new(None),
            state: RwLock::new(SessionState::Connected),
            last_ping: RwLock::new(Instant::now()),
            created_at: Instant::now(),
            message_tx: None,
        }
    }

    /// Create a new session with message channel
    pub fn with_channel(addr: SocketAddr, message_tx: mpsc::UnboundedSender<S2CMessage>) -> Self {
        Self {
            id: Uuid::new_v4(),
            addr,
            user: RwLock::new(None),
            state: RwLock::new(SessionState::Connected),
            last_ping: RwLock::new(Instant::now()),
            created_at: Instant::now(),
            message_tx: Some(message_tx),
        }
    }

    /// Send a message to this session
    pub fn send_message(&self, message: S2CMessage) -> Result<()> {
        if let Some(tx) = &self.message_tx {
            tx.send(message)
                .map_err(|_| anyhow::anyhow!("Failed to send message: channel closed"))?;
            Ok(())
        } else {
            anyhow::bail!("No message channel available")
        }
    }

    /// Set user info after authentication
    pub async fn authenticate(&self, user_id: String, nickname: String) {
        let mut user = self.user.write().await;
        *user = Some(UserInfo { user_id, nickname });

        let mut state = self.state.write().await;
        *state = SessionState::Authenticated;
    }

    /// Update last ping timestamp
    pub async fn update_ping(&self) {
        let mut last_ping = self.last_ping.write().await;
        *last_ping = Instant::now();
    }

    /// Check if session is timed out
    pub async fn is_timed_out(&self, timeout_secs: u64) -> bool {
        let last_ping = self.last_ping.read().await;
        last_ping.elapsed().as_secs() > timeout_secs
    }

    /// Get user ID if authenticated
    pub async fn user_id(&self) -> Option<String> {
        let user = self.user.read().await;
        user.as_ref().map(|u| u.user_id.clone())
    }

    /// Get nickname if authenticated
    pub async fn nickname(&self) -> Option<String> {
        let user = self.user.read().await;
        user.as_ref().map(|u| u.nickname.clone())
    }

    /// Join a room
    pub async fn join_room(&self, room_id: String) {
        let mut state = self.state.write().await;
        *state = SessionState::InRoom { room_id };
    }

    /// Leave room
    pub async fn leave_room(&self) {
        let mut state = self.state.write().await;
        if matches!(*state, SessionState::InRoom { .. }) {
            *state = SessionState::Authenticated;
        }
    }

    /// Suspend session (for reconnection)
    pub async fn suspend(&self) {
        let mut state = self.state.write().await;
        *state = SessionState::Suspended { since: Instant::now() };
    }

    /// Check if session is suspended
    pub async fn is_suspended(&self) -> bool {
        let state = self.state.read().await;
        matches!(*state, SessionState::Suspended { .. })
    }

    /// Check if suspension has expired
    pub async fn is_suspension_expired(&self, timeout_secs: u64) -> bool {
        let state = self.state.read().await;
        if let SessionState::Suspended { since } = *state {
            since.elapsed().as_secs() > timeout_secs
        } else {
            false
        }
    }
}

/// Session manager
pub struct SessionManager {
    sessions: DashMap<Uuid, Arc<Session>>,
    sessions_by_user: DashMap<String, Uuid>,
}

impl SessionManager {
    /// Create a new session manager
    pub fn new() -> Self {
        Self {
            sessions: DashMap::new(),
            sessions_by_user: DashMap::new(),
        }
    }

    /// Add a new session
    pub fn add(&self, session: Arc<Session>) {
        self.sessions.insert(session.id, session);
    }

    /// Get a session by ID
    pub fn get(&self, id: &Uuid) -> Option<Arc<Session>> {
        self.sessions.get(id).map(|entry| entry.value().clone())
    }

    /// Get a session by user ID
    pub fn get_by_user(&self, user_id: &str) -> Option<Arc<Session>> {
        if let Some(session_id) = self.sessions_by_user.get(user_id) {
            self.get(session_id.value())
        } else {
            None
        }
    }

    /// Remove a session
    pub async fn remove(&self, id: &Uuid) -> Option<Arc<Session>> {
        if let Some((_, session)) = self.sessions.remove(id) {
            // Also remove from user index
            if let Some(user) = session.user.read().await.as_ref() {
                self.sessions_by_user.remove(&user.user_id);
            }
            Some(session)
        } else {
            None
        }
    }

    /// Link session to user ID (after authentication)
    pub fn link_user(&self, session_id: Uuid, user_id: String) {
        self.sessions_by_user.insert(user_id, session_id);
    }

    /// Get all sessions
    pub fn all(&self) -> Vec<Arc<Session>> {
        self.sessions.iter().map(|entry| entry.value().clone()).collect()
    }

    /// Count active sessions
    pub fn count(&self) -> usize {
        self.sessions.len()
    }

    /// Remove timed out sessions
    pub async fn cleanup_timed_out(&self, timeout_secs: u64) -> Vec<Arc<Session>> {
        let mut removed = Vec::new();

        // Find timed out sessions
        let to_remove: Vec<Uuid> = {
            let mut ids = Vec::new();
            for entry in self.sessions.iter() {
                if entry.value().is_timed_out(timeout_secs).await {
                    ids.push(*entry.key());
                }
            }
            ids
        };

        // Remove them
        for id in to_remove {
            if let Some(session) = self.remove(&id).await {
                removed.push(session);
            }
        }

        removed
    }

    /// Remove expired suspended sessions
    pub async fn cleanup_suspended(&self, timeout_secs: u64) -> Vec<Arc<Session>> {
        let mut removed = Vec::new();

        // Find expired suspended sessions
        let to_remove: Vec<Uuid> = {
            let mut ids = Vec::new();
            for entry in self.sessions.iter() {
                if entry.value().is_suspension_expired(timeout_secs).await {
                    ids.push(*entry.key());
                }
            }
            ids
        };

        // Remove them
        for id in to_remove {
            if let Some(session) = self.remove(&id).await {
                removed.push(session);
            }
        }

        removed
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[tokio::test]
    async fn test_session_creation() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session = Session::new(addr);

        assert_eq!(session.addr, addr);
        assert!(session.user.read().await.is_none());

        let state = session.state.read().await;
        assert_eq!(*state, SessionState::Connected);
    }

    #[tokio::test]
    async fn test_session_authentication() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session = Session::new(addr);

        session.authenticate("user123".to_string(), "TestPlayer".to_string()).await;

        assert_eq!(session.user_id().await, Some("user123".to_string()));
        assert_eq!(session.nickname().await, Some("TestPlayer".to_string()));

        let state = session.state.read().await;
        assert_eq!(*state, SessionState::Authenticated);
    }

    #[tokio::test]
    async fn test_session_manager() {
        let manager = SessionManager::new();
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session = Arc::new(Session::new(addr));

        // Add session
        manager.add(session.clone());
        assert_eq!(manager.count(), 1);

        // Get session
        let retrieved = manager.get(&session.id);
        assert!(retrieved.is_some());

        // Remove session
        let removed = manager.remove(&session.id).await;
        assert!(removed.is_some());
        assert_eq!(manager.count(), 0);
    }

    #[tokio::test]
    async fn test_session_timeout() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session = Session::new(addr);

        // Initially not timed out
        assert!(!session.is_timed_out(10).await);

        // Wait a bit and check again (should still not be timed out with 10s timeout)
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        assert!(!session.is_timed_out(10).await);
    }

    #[tokio::test]
    async fn test_session_room_management() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session = Session::new(addr);

        // Authenticate first
        session.authenticate("user123".to_string(), "TestPlayer".to_string()).await;

        // Join room
        session.join_room("room456".to_string()).await;
        let state = session.state.read().await;
        assert!(matches!(*state, SessionState::InRoom { .. }));
        drop(state);

        // Leave room
        session.leave_room().await;
        let state = session.state.read().await;
        assert_eq!(*state, SessionState::Authenticated);
    }
}
