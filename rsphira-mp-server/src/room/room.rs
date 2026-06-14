use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;
use dashmap::DashMap;
use uuid::Uuid;
use anyhow::Result;
use rsphira_mp_common::types::GameState;
use rsphira_mp_common::protocol::S2CMessage;
use crate::session::Session;

/// Player state in a room
#[derive(Debug, Clone)]
pub struct PlayerState {
    pub session_id: Uuid,
    pub user_id: String,
    pub nickname: String,
    pub ready: bool,
    pub score: Option<i32>,
    pub finished: bool,
}

/// Room configuration
#[derive(Debug, Clone)]
pub struct RoomConfig {
    pub name: String,
    pub max_players: u8,
    pub password: Option<String>,
}

impl Default for RoomConfig {
    fn default() -> Self {
        Self {
            name: "New Room".to_string(),
            max_players: 8,
            password: None,
        }
    }
}

/// Game room
pub struct Room {
    /// Unique room ID
    pub id: String,
    /// Room configuration
    pub config: RwLock<RoomConfig>,
    /// Room owner user ID
    pub owner_id: RwLock<String>,
    /// Current game state
    pub state: RwLock<GameState>,
    /// Players in the room
    pub players: DashMap<String, PlayerState>,
    /// Selected chart ID
    pub chart_id: RwLock<Option<String>>,
    /// Room creation time
    pub created_at: Instant,
    /// Last activity time
    pub last_activity: RwLock<Instant>,
    /// Whether room is locked
    pub locked: RwLock<bool>,
}

impl Room {
    /// Create a new room
    pub fn new(id: String, owner_id: String, config: RoomConfig) -> Self {
        Self {
            id,
            config: RwLock::new(config),
            owner_id: RwLock::new(owner_id),
            state: RwLock::new(GameState::SelectChart),
            players: DashMap::new(),
            chart_id: RwLock::new(None),
            created_at: Instant::now(),
            last_activity: RwLock::new(Instant::now()),
            locked: RwLock::new(false),
        }
    }

    /// Add a player to the room
    pub async fn add_player(&self, session: &Arc<Session>) -> Result<()> {
        let config = self.config.read().await;

        // Check if room is full
        if self.players.len() >= config.max_players as usize {
            anyhow::bail!("Room is full");
        }

        // Check if room is locked
        if *self.locked.read().await {
            anyhow::bail!("Room is locked");
        }

        let user_id = session.user_id().await
            .ok_or_else(|| anyhow::anyhow!("User not authenticated"))?;

        let nickname = session.nickname().await
            .ok_or_else(|| anyhow::anyhow!("User not authenticated"))?;

        // Add player
        let player = PlayerState {
            session_id: session.id,
            user_id: user_id.clone(),
            nickname,
            ready: false,
            score: None,
            finished: false,
        };

        self.players.insert(user_id, player);
        self.update_activity().await;

        Ok(())
    }

    /// Remove a player from the room
    pub async fn remove_player(&self, user_id: &str) -> Result<Option<PlayerState>> {
        let player = self.players.remove(user_id).map(|(_, p)| p);
        self.update_activity().await;
        Ok(player)
    }

    /// Get a player by user ID
    pub fn get_player(&self, user_id: &str) -> Option<PlayerState> {
        self.players.get(user_id).map(|entry| entry.value().clone())
    }

    /// Mark a player as ready
    pub async fn set_player_ready(&self, user_id: &str, ready: bool) -> Result<()> {
        if let Some(mut player) = self.players.get_mut(user_id) {
            player.ready = ready;
            self.update_activity().await;
            Ok(())
        } else {
            anyhow::bail!("Player not found")
        }
    }

    /// Check if all players are ready
    pub fn all_players_ready(&self) -> bool {
        if self.players.is_empty() {
            return false;
        }

        self.players.iter().all(|entry| entry.value().ready)
    }

    /// Get player count
    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    /// Check if user is the owner
    pub async fn is_owner(&self, user_id: &str) -> bool {
        let owner = self.owner_id.read().await;
        *owner == user_id
    }

    /// Transfer ownership to another player
    pub async fn transfer_ownership(&self, new_owner_id: String) -> Result<()> {
        if !self.players.contains_key(&new_owner_id) {
            anyhow::bail!("New owner not in room");
        }

        let mut owner = self.owner_id.write().await;
        *owner = new_owner_id;
        Ok(())
    }

    /// Select a chart
    pub async fn select_chart(&self, chart_id: String) -> Result<()> {
        let mut chart = self.chart_id.write().await;
        *chart = Some(chart_id);
        self.update_activity().await;
        Ok(())
    }

    /// Get selected chart ID
    pub async fn get_chart_id(&self) -> Option<String> {
        let chart = self.chart_id.read().await;
        chart.clone()
    }

    /// Update last activity time
    async fn update_activity(&self) {
        let mut last_activity = self.last_activity.write().await;
        *last_activity = Instant::now();
    }

    /// Check if room is idle
    pub async fn is_idle(&self, timeout_secs: u64) -> bool {
        let last_activity = self.last_activity.read().await;
        last_activity.elapsed().as_secs() > timeout_secs
    }

    /// Lock the room
    pub async fn set_locked(&self, locked: bool) {
        let mut lock = self.locked.write().await;
        *lock = locked;
    }

    /// Broadcast a message to all players in the room
    pub async fn broadcast(
        &self,
        message: S2CMessage,
        exclude_user: Option<&str>,
        send_fn: impl Fn(Uuid, S2CMessage) + Send + Sync,
    ) {
        for entry in self.players.iter() {
            let player = entry.value();

            // Skip excluded user
            if let Some(exclude) = exclude_user {
                if player.user_id == exclude {
                    continue;
                }
            }

            send_fn(player.session_id, message.clone());
        }
    }

    /// Get all player user IDs
    pub fn get_player_ids(&self) -> Vec<String> {
        self.players.iter().map(|entry| entry.key().clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    #[tokio::test]
    async fn test_room_creation() {
        let config = RoomConfig::default();
        let room = Room::new("room123".to_string(), "user1".to_string(), config);

        assert_eq!(room.id, "room123");
        assert!(room.is_owner("user1").await);
        assert_eq!(room.player_count(), 0);
    }

    #[tokio::test]
    async fn test_add_player() {
        let config = RoomConfig::default();
        let room = Room::new("room123".to_string(), "user1".to_string(), config);

        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session = Arc::new(Session::new(addr));
        session.authenticate("user2".to_string(), "Player2".to_string()).await;

        let result = room.add_player(&session).await;
        assert!(result.is_ok());
        assert_eq!(room.player_count(), 1);
    }

    #[tokio::test]
    async fn test_room_capacity() {
        let mut config = RoomConfig::default();
        config.max_players = 2;
        let room = Room::new("room123".to_string(), "user1".to_string(), config);

        // Add first player
        let addr1 = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session1 = Arc::new(Session::new(addr1));
        session1.authenticate("user2".to_string(), "Player2".to_string()).await;
        room.add_player(&session1).await.unwrap();

        // Add second player
        let addr2 = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8081);
        let session2 = Arc::new(Session::new(addr2));
        session2.authenticate("user3".to_string(), "Player3".to_string()).await;
        room.add_player(&session2).await.unwrap();

        // Try to add third player (should fail)
        let addr3 = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8082);
        let session3 = Arc::new(Session::new(addr3));
        session3.authenticate("user4".to_string(), "Player4".to_string()).await;
        let result = room.add_player(&session3).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_player_ready() {
        let config = RoomConfig::default();
        let room = Room::new("room123".to_string(), "user1".to_string(), config);

        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session = Arc::new(Session::new(addr));
        session.authenticate("user2".to_string(), "Player2".to_string()).await;
        room.add_player(&session).await.unwrap();

        // Initially not ready
        assert!(!room.all_players_ready());

        // Mark as ready
        room.set_player_ready("user2", true).await.unwrap();
        assert!(room.all_players_ready());
    }

    #[tokio::test]
    async fn test_ownership_transfer() {
        let config = RoomConfig::default();
        let room = Room::new("room123".to_string(), "user1".to_string(), config);

        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let session = Arc::new(Session::new(addr));
        session.authenticate("user2".to_string(), "Player2".to_string()).await;
        room.add_player(&session).await.unwrap();

        // Transfer ownership
        room.transfer_ownership("user2".to_string()).await.unwrap();
        assert!(room.is_owner("user2").await);
        assert!(!room.is_owner("user1").await);
    }
}
