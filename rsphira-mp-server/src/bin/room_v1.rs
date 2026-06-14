// Room Management V1 - 基于官方 Phira 协议

use std::sync::Arc;
use tokio::sync::RwLock;
use dashmap::DashMap;
use anyhow::Result;
use rsphira_mp_common::protocol_v1::{UserInfo, RoomState};

/// 玩家信息
#[derive(Debug, Clone)]
pub struct PlayerInfo {
    pub user: UserInfo,
    pub connection_id: String,
    pub is_ready: bool,
    pub is_finished: bool,
    pub score: Option<PlayerScore>,
}

/// 玩家分数
#[derive(Debug, Clone)]
pub struct PlayerScore {
    pub score: i32,
    pub accuracy: f32,
    pub perfect: i32,
    pub good: i32,
    pub bad: i32,
    pub miss: i32,
    pub max_combo: i32,
    pub finish_time: u64,
}

/// 房间
pub struct Room {
    pub id: String,
    pub owner_id: i32,
    pub state: RwLock<RoomState>,
    pub players: DashMap<i32, PlayerInfo>,
    pub selected_chart: RwLock<Option<i32>>,
    pub locked: RwLock<bool>,
    pub cycle: RwLock<bool>,
    pub live: RwLock<bool>,
    pub max_players: RwLock<usize>,
}

impl Room {
    pub fn new(id: String, owner_id: i32, max_players: usize) -> Self {
        Room {
            id,
            owner_id,
            state: RwLock::new(RoomState::SelectChart { chart_id: None }),
            players: DashMap::new(),
            selected_chart: RwLock::new(None),
            locked: RwLock::new(false),
            cycle: RwLock::new(false),
            live: RwLock::new(false),
            max_players: RwLock::new(max_players),
        }
    }

    pub fn add_player(&self, user: UserInfo, connection_id: String) -> Result<()> {
        let player = PlayerInfo {
            user: user.clone(),
            connection_id,
            is_ready: false,
            is_finished: false,
            score: None,
        };
        self.players.insert(user.id, player);
        Ok(())
    }

    pub fn remove_player(&self, user_id: i32) {
        self.players.remove(&user_id);
    }

    pub fn is_owner(&self, user_id: i32) -> bool {
        self.owner_id == user_id
    }

    pub fn get_owner_id(&self) -> i32 {
        self.owner_id
    }

    pub fn get_player_ids(&self) -> Vec<i32> {
        self.players.iter().map(|entry| *entry.key()).collect()
    }

    pub fn get_users(&self) -> Vec<UserInfo> {
        self.players
            .iter()
            .map(|entry| entry.value().user.clone())
            .collect()
    }

    pub async fn all_players_ready(&self) -> bool {
        if self.players.is_empty() {
            return false;
        }
        self.players.iter().all(|entry| entry.value().is_ready)
    }

    pub async fn all_players_finished(&self) -> bool {
        if self.players.is_empty() {
            return false;
        }
        self.players.iter().all(|entry| entry.value().is_finished)
    }

    pub async fn set_player_ready(&self, user_id: i32, ready: bool) -> Result<()> {
        if let Some(mut player) = self.players.get_mut(&user_id) {
            player.is_ready = ready;
        }
        Ok(())
    }

    pub async fn set_player_finished(&self, user_id: i32, score: Option<PlayerScore>) -> Result<()> {
        if let Some(mut player) = self.players.get_mut(&user_id) {
            player.is_finished = true;
            player.score = score;
        }
        Ok(())
    }

    pub async fn reset_ready_status(&self) {
        for mut player in self.players.iter_mut() {
            player.is_ready = false;
            player.is_finished = false;
            player.score = None;
        }
    }
}

/// 房间管理器
pub struct RoomManager {
    rooms: DashMap<String, Arc<Room>>,
    user_rooms: DashMap<i32, String>,
}

impl RoomManager {
    pub fn new() -> Self {
        RoomManager {
            rooms: DashMap::new(),
            user_rooms: DashMap::new(),
        }
    }

    pub fn create_room(&self, room_id: String, owner_id: i32, max_players: usize) -> Arc<Room> {
        let room = Arc::new(Room::new(room_id.clone(), owner_id, max_players));
        self.rooms.insert(room_id.clone(), room.clone());
        self.user_rooms.insert(owner_id, room_id);
        room
    }

    pub fn get_room(&self, room_id: &str) -> Option<Arc<Room>> {
        self.rooms.get(room_id).map(|r| r.clone())
    }

    pub fn get_room_by_user(&self, user_id: i32) -> Option<Arc<Room>> {
        self.user_rooms
            .get(&user_id)
            .and_then(|room_id| self.rooms.get(room_id.as_str()).map(|r| r.clone()))
    }

    pub fn add_player_to_room(
        &self,
        room_id: &str,
        user: UserInfo,
        connection_id: String,
    ) -> Result<()> {
        if let Some(room) = self.get_room(room_id) {
            room.add_player(user.clone(), connection_id)?;
            self.user_rooms.insert(user.id, room_id.to_string());
            Ok(())
        } else {
            anyhow::bail!("Room not found")
        }
    }

    pub fn remove_player_from_room(&self, user_id: i32) -> Option<(Arc<Room>, bool)> {
        if let Some((_key, room_id)) = self.user_rooms.remove(&user_id) {
            if let Some(room) = self.get_room(&room_id) {
                room.remove_player(user_id);

                // Check if room is empty
                let is_empty = room.players.is_empty();

                if is_empty {
                    self.rooms.remove(&room_id);
                    return Some((room, true));
                }

                return Some((room, false));
            }
        }
        None
    }

    pub fn delete_room(&self, room_id: &str) {
        if let Some((_key, room)) = self.rooms.remove(room_id) {
            // Remove all players from user_rooms mapping
            for entry in room.players.iter() {
                self.user_rooms.remove(entry.key());
            }
        }
    }

    pub fn count(&self) -> usize {
        self.rooms.len()
    }
}
