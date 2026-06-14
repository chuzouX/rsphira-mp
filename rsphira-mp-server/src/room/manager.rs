use std::sync::Arc;
use dashmap::DashMap;
use anyhow::Result;
use crate::room::room::{Room, RoomConfig};

/// Room manager
pub struct RoomManager {
    rooms: DashMap<String, Arc<Room>>,
    rooms_by_owner: DashMap<String, String>,
}

impl RoomManager {
    /// Create a new room manager
    pub fn new() -> Self {
        Self {
            rooms: DashMap::new(),
            rooms_by_owner: DashMap::new(),
        }
    }

    /// Create a new room
    pub fn create_room(&self, room_id: String, owner_id: String, config: RoomConfig) -> Arc<Room> {
        let room = Arc::new(Room::new(room_id.clone(), owner_id.clone(), config));

        self.rooms.insert(room_id.clone(), room.clone());
        self.rooms_by_owner.insert(owner_id, room_id);

        room
    }

    /// Get a room by ID
    pub fn get(&self, room_id: &str) -> Option<Arc<Room>> {
        self.rooms.get(room_id).map(|entry| entry.value().clone())
    }

    /// Get a room by owner ID
    pub fn get_by_owner(&self, owner_id: &str) -> Option<Arc<Room>> {
        if let Some(room_id) = self.rooms_by_owner.get(owner_id) {
            self.get(room_id.value())
        } else {
            None
        }
    }

    /// Remove a room
    pub fn remove(&self, room_id: &str) -> Option<Arc<Room>> {
        if let Some((_, room)) = self.rooms.remove(room_id) {
            // Remove from owner index (extract owner_id first)
            let owner_id = {
                let owner = room.owner_id.blocking_read();
                owner.clone()
            };
            self.rooms_by_owner.remove(&owner_id);
            Some(room)
        } else {
            None
        }
    }

    /// Get all room IDs
    pub fn all_room_ids(&self) -> Vec<String> {
        self.rooms.iter().map(|entry| entry.key().clone()).collect()
    }

    /// Count total rooms
    pub fn count(&self) -> usize {
        self.rooms.len()
    }

    /// Remove empty rooms
    pub fn cleanup_empty(&self) -> Vec<Arc<Room>> {
        let mut removed = Vec::new();

        // Find empty rooms
        let to_remove: Vec<String> = self.rooms
            .iter()
            .filter(|entry| entry.value().player_count() == 0)
            .map(|entry| entry.key().clone())
            .collect();

        // Remove them
        for room_id in to_remove {
            if let Some(room) = self.remove(&room_id) {
                removed.push(room);
            }
        }

        removed
    }

    /// Remove idle rooms
    pub async fn cleanup_idle(&self, timeout_secs: u64) -> Vec<Arc<Room>> {
        let mut removed = Vec::new();

        // Find idle rooms
        let to_remove: Vec<String> = {
            let mut ids = Vec::new();
            for entry in self.rooms.iter() {
                if entry.value().is_idle(timeout_secs).await {
                    ids.push(entry.key().clone());
                }
            }
            ids
        };

        // Remove them
        for room_id in to_remove {
            if let Some(room) = self.remove(&room_id) {
                removed.push(room);
            }
        }

        removed
    }

    /// Generate a unique room ID
    pub fn generate_room_id(&self) -> String {
        use rand::Rng;
        const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        const ID_LEN: usize = 6;

        loop {
            let mut rng = rand::thread_rng();
            let id: String = (0..ID_LEN)
                .map(|_| {
                    let idx = rng.gen_range(0..CHARSET.len());
                    CHARSET[idx] as char
                })
                .collect();

            if !self.rooms.contains_key(&id) {
                return id;
            }
        }
    }
}

impl Default for RoomManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_room_manager_creation() {
        let manager = RoomManager::new();
        assert_eq!(manager.count(), 0);
    }

    #[test]
    fn test_create_and_get_room() {
        let manager = RoomManager::new();
        let config = RoomConfig::default();

        let room = manager.create_room("room123".to_string(), "user1".to_string(), config);
        assert_eq!(room.id, "room123");
        assert_eq!(manager.count(), 1);

        let retrieved = manager.get("room123");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_get_room_by_owner() {
        let manager = RoomManager::new();
        let config = RoomConfig::default();

        manager.create_room("room123".to_string(), "user1".to_string(), config);

        let room = manager.get_by_owner("user1");
        assert!(room.is_some());
        assert_eq!(room.unwrap().id, "room123");
    }

    #[test]
    fn test_remove_room() {
        let manager = RoomManager::new();
        let config = RoomConfig::default();

        manager.create_room("room123".to_string(), "user1".to_string(), config);
        assert_eq!(manager.count(), 1);

        let removed = manager.remove("room123");
        assert!(removed.is_some());
        assert_eq!(manager.count(), 0);
    }

    #[test]
    fn test_generate_room_id() {
        let manager = RoomManager::new();

        let id1 = manager.generate_room_id();
        let id2 = manager.generate_room_id();

        assert_eq!(id1.len(), 6);
        assert_eq!(id2.len(), 6);
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_cleanup_empty() {
        let manager = RoomManager::new();
        let config = RoomConfig::default();

        // Create two rooms
        manager.create_room("room1".to_string(), "user1".to_string(), config.clone());
        manager.create_room("room2".to_string(), "user2".to_string(), config);

        // Both are empty, should be removed
        let removed = manager.cleanup_empty();
        assert_eq!(removed.len(), 2);
        assert_eq!(manager.count(), 0);
    }
}
