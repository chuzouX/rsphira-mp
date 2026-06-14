mod session;
mod state;
mod auth;
mod room;

use tokio::net::TcpListener;
use tokio::time::{interval, Duration};
use tokio::sync::mpsc;
use tracing::{info, error, warn, debug};
use anyhow::Result;
use std::sync::Arc;
use uuid::Uuid;
use rsphira_mp_common::connection::Connection;
use rsphira_mp_common::protocol::{C2SMessage, S2CMessage};
use rsphira_mp_common::types::RoomConfig as ProtocolRoomConfig;
use crate::session::Session;
use crate::state::ServerState;
use crate::auth::AuthService;
use crate::room::{RoomConfig, StateMachine};

const HEARTBEAT_CHECK_INTERVAL: u64 = 5; // Check every 5 seconds
const SESSION_TIMEOUT: u64 = 10; // Timeout after 10 seconds
const DANGLING_TIMEOUT: u64 = 10; // Reconnection window: 10 seconds

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing/logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::DEBUG.into())
        )
        .with_target(false)
        .with_thread_ids(true)
        .init();

    info!("Starting rsphira-mp server...");

    // Create global state
    let state = Arc::new(ServerState::new());

    // Create authentication service
    let auth_service = Arc::new(
        AuthService::new("https://phira.5wyxi.com".to_string())?
    );

    // Spawn heartbeat monitor task
    let state_clone = state.clone();
    tokio::spawn(async move {
        heartbeat_monitor(state_clone).await;
    });

    // Bind to all interfaces on port 12345
    let addr = "0.0.0.0:12345";
    let listener = TcpListener::bind(addr).await?;
    info!("Server listening on {}", addr);
    info!("Active sessions: {}", state.sessions.count());

    // Accept connections in a loop
    loop {
        match listener.accept().await {
            Ok((socket, addr)) => {
                info!("New connection from {}", addr);

                // Create message channel
                let (message_tx, message_rx) = mpsc::unbounded_channel();

                // Create session with channel
                let session = Arc::new(Session::with_channel(addr, message_tx));
                let session_id = session.id;
                state.sessions.add(session.clone());

                info!("Session created: {} (total: {})", session_id, state.sessions.count());

                // Clone Arc for the task
                let state_clone = state.clone();
                let auth_service_clone = auth_service.clone();

                // Spawn a new task to handle this connection
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(
                        socket,
                        session_id,
                        message_rx,
                        state_clone,
                        auth_service_clone,
                    ).await {
                        error!("Connection error for session {}: {}", session_id, e);
                    }
                });
            }
            Err(e) => {
                error!("Failed to accept connection: {}", e);
            }
        }
    }
}

/// Heartbeat monitor task
async fn heartbeat_monitor(state: Arc<ServerState>) {
    let mut ticker = interval(Duration::from_secs(HEARTBEAT_CHECK_INTERVAL));

    loop {
        ticker.tick().await;

        // Cleanup timed out sessions
        let timed_out = state.sessions.cleanup_timed_out(SESSION_TIMEOUT).await;
        for session in timed_out {
            warn!("Session {} timed out", session.id);
        }

        // Cleanup expired suspended sessions
        let expired = state.sessions.cleanup_suspended(DANGLING_TIMEOUT).await;
        for session in expired {
            warn!("Suspended session {} expired", session.id);
        }

        // Log active session count periodically
        let count = state.sessions.count();
        if count > 0 {
            debug!("Active sessions: {}", count);
        }
    }
}


async fn handle_connection(
    socket: tokio::net::TcpStream,
    session_id: Uuid,
    mut message_rx: mpsc::UnboundedReceiver<S2CMessage>,
    state: Arc<ServerState>,
    auth_service: Arc<AuthService>,
) -> Result<()> {
    let session = state.sessions.get(&session_id)
        .ok_or_else(|| anyhow::anyhow!("Session not found"))?;

    info!("Handling connection for session {}", session_id);

    let mut conn = Connection::new(socket)?;

    // Read protocol version first (1 byte)
    let version = conn.read_protocol_version().await?;
    info!("Client protocol version: {}", version);

    if version != 1 {
        warn!("Unsupported protocol version: {}", version);
        // Continue anyway for now
    }

    loop {
        tokio::select! {
            // Read message from client
            msg_result = conn.read_c2s() => {
                match msg_result {
                    Ok(msg) => {
                        // Handle the message
                        match handle_message(&mut conn, &session, msg, &auth_service, &state).await {
                            Ok(should_continue) => {
                                if !should_continue {
                                    info!("Closing connection to {}", session.addr);
                                    break;
                                }
                            }
                            Err(e) => {
                                error!("Error handling message from {}: {}", session.addr, e);

                                // Send error response to client
                                let _ = conn.write_s2c(&S2CMessage::Error {
                                    message: format!("Server error: {}", e),
                                }).await;

                                break;
                            }
                        }
                    }
                    Err(e) => {
                        // Check if it's a clean disconnect
                        if e.to_string().contains("EOF") || e.to_string().contains("connection") {
                            info!("Client {} disconnected", session.addr);
                        } else {
                            warn!("Error reading from {}: {}", session.addr, e);
                        }
                        break;
                    }
                }
            }

            // Receive message from channel (for broadcast)
            Some(msg) = message_rx.recv() => {
                if let Err(e) = conn.write_s2c(&msg).await {
                    error!("Error sending message to {}: {}", session.addr, e);
                    break;
                }
            }
        }
    }

    // Handle disconnection
    info!("Connection closed for session {}", session_id);

    // Determine if should enter suspended state or clean up immediately
    let should_suspend = {
        let session_state = session.state.read().await;
        if let crate::session::SessionState::InRoom { room_id } = &*session_state {
            // Check if in game
            if let Some(room) = state.rooms.get(room_id) {
                let room_state = room.state.read().await;
                StateMachine::is_in_game(&room_state)
            } else {
                false
            }
        } else {
            false
        }
    };

    if should_suspend {
        // Enter suspended state (keep session for reconnection)
        session.suspend().await;
        info!("Session {} suspended (in-game disconnect)", session_id);
    } else {
        // Clean up immediately (not in game)
        // Remove from room if in one
        let user_id = session.user_id().await;
        let room_id = {
            let session_state = session.state.read().await;
            match &*session_state {
                crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                _ => None,
            }
        };

        if let (Some(user_id), Some(room_id)) = (user_id, room_id) {
            if let Some(room) = state.rooms.get(&room_id) {
                let was_owner = room.is_owner(&user_id).await;

                // Remove player
                let _ = room.remove_player(&user_id).await;
                info!("User {} removed from room {} (disconnect)", user_id, room_id);

                // Broadcast PlayerLeft
                let state_for_broadcast = state.clone();
                room.broadcast(
                    S2CMessage::PlayerLeft {
                        user_id: user_id.clone(),
                    },
                    Some(&user_id),
                    move |session_id, msg| {
                        if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                            let _ = target_session.send_message(msg);
                        }
                    },
                ).await;

                // Handle owner leaving
                if was_owner {
                    let player_ids = room.get_player_ids();
                    if let Some(new_owner_id) = player_ids.first() {
                        let _ = room.transfer_ownership(new_owner_id.clone()).await;
                        info!("Ownership transferred to {}", new_owner_id);
                    } else {
                        // Room empty
                        state.rooms.remove(&room_id);
                        info!("Room {} removed (empty after disconnect)", room_id);
                    }
                }
            }
        }

        // Remove session
        state.sessions.remove(&session_id).await;
        info!("Session {} removed (total: {})", session_id, state.sessions.count());
    }

    Ok(())
}

async fn handle_message(
    conn: &mut Connection,
    session: &Arc<Session>,
    msg: C2SMessage,
    auth_service: &Arc<AuthService>,
    state: &Arc<ServerState>,
) -> Result<bool> {
    match msg {
        C2SMessage::Ping => {
            // Update last ping time
            session.update_ping().await;

            // Respond with Pong
            conn.write_s2c(&S2CMessage::Pong).await?;
            Ok(true)
        }

        C2SMessage::Auth { token } => {
            info!("Auth request for session {}", session.id);

            // Verify token with Phira API
            match auth_service.verify_token(&token).await {
                Ok(user) => {
                    info!("Authentication successful for user: {} ({})", user.name, user.id);

                    // Update session
                    session.authenticate(user.id.clone(), user.name.clone()).await;

                    // Send success response
                    conn.write_s2c(&S2CMessage::AuthResult {
                        success: true,
                        user_id: Some(user.id),
                        nickname: Some(user.name),
                    }).await?;

                    Ok(true)
                }
                Err(e) => {
                    warn!("Authentication failed for session {}: {}", session.id, e);

                    // Send failure response
                    conn.write_s2c(&S2CMessage::AuthResult {
                        success: false,
                        user_id: None,
                        nickname: None,
                    }).await?;

                    // Close connection on auth failure
                    Ok(false)
                }
            }
        }

        C2SMessage::CreateRoom { config } => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            info!("Create room request from user: {}", user_id);

            // Convert protocol config to internal config
            let room_config = RoomConfig {
                name: config.name,
                max_players: config.max_players,
                password: config.password,
            };

            // Generate room ID
            let room_id = state.rooms.generate_room_id();

            // Create room
            let room = state.rooms.create_room(room_id.clone(), user_id.clone(), room_config);

            // Add owner as first player
            room.add_player(session).await?;

            // Update session state
            session.join_room(room_id.clone()).await;

            info!("Room {} created by user {}", room_id, user_id);

            // Send success response
            conn.write_s2c(&S2CMessage::RoomCreated {
                room_id: room_id.clone(),
            }).await?;

            conn.write_s2c(&S2CMessage::RoomJoined {
                room_id,
            }).await?;

            Ok(true)
        }

        C2SMessage::JoinRoom { room_id } => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            info!("Join room request: {} from user: {}", room_id, user_id);

            // Get room
            let room = state.rooms.get(&room_id)
                .ok_or_else(|| anyhow::anyhow!("Room not found"))?;

            // Check if can join
            let room_state = room.state.read().await;
            if !StateMachine::allows_join(&room_state) {
                conn.write_s2c(&S2CMessage::Error {
                    message: "Cannot join room in current state".to_string(),
                }).await?;
                return Ok(true);
            }
            drop(room_state);

            // Add player to room
            room.add_player(session).await?;

            // Update session state
            session.join_room(room_id.clone()).await;

            info!("User {} joined room {}", user_id, room_id);

            // Send success response
            conn.write_s2c(&S2CMessage::RoomJoined {
                room_id: room_id.clone(),
            }).await?;

            // Broadcast to other players
            let nickname = session.nickname().await.unwrap_or_default();
            let state_for_broadcast = state.clone();
            room.broadcast(
                S2CMessage::PlayerJoined {
                    user_id: user_id.clone(),
                    nickname,
                },
                Some(&user_id),
                move |session_id, msg| {
                    if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                        let _ = target_session.send_message(msg);
                    }
                },
            ).await;

            Ok(true)
        }

        C2SMessage::LeaveRoom => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            info!("Leave room request from user: {}", user_id);

            // Get current room from session state
            let room_id = {
                let state = session.state.read().await;
                match &*state {
                    crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                    _ => None,
                }
            };

            if let Some(room_id) = room_id {
                // Get room
                if let Some(room) = state.rooms.get(&room_id) {
                    let was_owner = room.is_owner(&user_id).await;

                    // Remove player from room
                    room.remove_player(&user_id).await?;

                    // Update session state
                    session.leave_room().await;

                    info!("User {} left room {}", user_id, room_id);

                    // Broadcast PlayerLeft to other players
                    let state_for_broadcast = state.clone();
                    room.broadcast(
                        S2CMessage::PlayerLeft {
                            user_id: user_id.clone(),
                        },
                        Some(&user_id),
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;

                    // Handle owner leaving
                    if was_owner {
                        let player_ids = room.get_player_ids();
                        if let Some(new_owner_id) = player_ids.first() {
                            // Transfer ownership to first player
                            room.transfer_ownership(new_owner_id.clone()).await?;
                            info!("Ownership of room {} transferred to {}", room_id, new_owner_id);

                            // TODO: Notify new owner
                        } else {
                            // Room is empty, remove it
                            state.rooms.remove(&room_id);
                            info!("Room {} removed (empty)", room_id);
                        }
                    }
                }
            }

            Ok(true)
        }

        C2SMessage::SelectChart { chart_id } => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            info!("Select chart: {} by user: {}", chart_id, user_id);

            // Get current room from session state
            let room_id = {
                let state = session.state.read().await;
                match &*state {
                    crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                    _ => None,
                }
            };

            if let Some(room_id) = room_id {
                if let Some(room) = state.rooms.get(&room_id) {
                    // Check if user is owner
                    if !room.is_owner(&user_id).await {
                        conn.write_s2c(&S2CMessage::Error {
                            message: "Only room owner can select chart".to_string(),
                        }).await?;
                        return Ok(true);
                    }

                    // Get current state
                    let current_state = room.state.read().await.clone();

                    // Validate state transition
                    if !StateMachine::can_transition(&current_state, &rsphira_mp_common::types::GameState::WaitForReady) {
                        conn.write_s2c(&S2CMessage::Error {
                            message: "Cannot select chart in current state".to_string(),
                        }).await?;
                        return Ok(true);
                    }

                    // Select chart
                    room.select_chart(chart_id.clone()).await?;

                    // Update state to WaitForReady
                    let mut room_state = room.state.write().await;
                    *room_state = rsphira_mp_common::types::GameState::WaitForReady;
                    drop(room_state);

                    // Broadcast ChartSelected
                    let state_for_broadcast = state.clone();
                    room.broadcast(
                        S2CMessage::ChartSelected {
                            chart_id: chart_id.clone(),
                        },
                        None, // Send to all players including sender
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;

                    // Broadcast StateChanged
                    let state_for_broadcast2 = state.clone();
                    room.broadcast(
                        S2CMessage::StateChanged {
                            new_state: rsphira_mp_common::types::GameState::WaitForReady,
                        },
                        None,
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast2.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;

                    info!("Chart {} selected for room {}", chart_id, room_id);
                }
            }

            Ok(true)
        }

        C2SMessage::Ready => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            info!("Player ready: {}", user_id);

            // Get current room from session state
            let room_id = {
                let state = session.state.read().await;
                match &*state {
                    crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                    _ => None,
                }
            };

            if let Some(room_id) = room_id {
                if let Some(room) = state.rooms.get(&room_id) {
                    // Mark player as ready
                    room.set_player_ready(&user_id, true).await?;

                    // Broadcast PlayerReady
                    let state_for_broadcast = state.clone();
                    room.broadcast(
                        S2CMessage::PlayerReady {
                            user_id: user_id.clone(),
                        },
                        None,
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;

                    // Check if all players are ready
                    if room.all_players_ready() {
                        info!("All players ready in room {}, starting game", room_id);

                        // Transition to Playing
                        let mut room_state = room.state.write().await;
                        *room_state = rsphira_mp_common::types::GameState::Playing;
                        drop(room_state);

                        // Broadcast GameStarted
                        let start_time = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs();

                        let state_for_broadcast2 = state.clone();
                        room.broadcast(
                            S2CMessage::GameStarted { start_time },
                            None,
                            move |session_id, msg| {
                                if let Some(target_session) = state_for_broadcast2.sessions.get(&session_id) {
                                    let _ = target_session.send_message(msg);
                                }
                            },
                        ).await;

                        // Broadcast StateChanged
                        let state_for_broadcast3 = state.clone();
                        room.broadcast(
                            S2CMessage::StateChanged {
                                new_state: rsphira_mp_common::types::GameState::Playing,
                            },
                            None,
                            move |session_id, msg| {
                                if let Some(target_session) = state_for_broadcast3.sessions.get(&session_id) {
                                    let _ = target_session.send_message(msg);
                                }
                            },
                        ).await;
                    }
                }
            }

            Ok(true)
        }

        C2SMessage::StartGame => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            info!("Start game request from user: {}", user_id);

            // Get current room from session state
            let room_id = {
                let state = session.state.read().await;
                match &*state {
                    crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                    _ => None,
                }
            };

            if let Some(room_id) = room_id {
                if let Some(room) = state.rooms.get(&room_id) {
                    // Check if user is owner
                    if !room.is_owner(&user_id).await {
                        conn.write_s2c(&S2CMessage::Error {
                            message: "Only room owner can start game".to_string(),
                        }).await?;
                        return Ok(true);
                    }

                    // Force start game (even if not all players are ready)
                    let mut room_state = room.state.write().await;
                    *room_state = rsphira_mp_common::types::GameState::Playing;
                    drop(room_state);

                    // Broadcast GameStarted
                    let start_time = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs();

                    let state_for_broadcast = state.clone();
                    room.broadcast(
                        S2CMessage::GameStarted { start_time },
                        None,
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;

                    // Broadcast StateChanged
                    let state_for_broadcast2 = state.clone();
                    room.broadcast(
                        S2CMessage::StateChanged {
                            new_state: rsphira_mp_common::types::GameState::Playing,
                        },
                        None,
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast2.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;

                    info!("Game started in room {} by owner", room_id);
                }
            }

            Ok(true)
        }

        C2SMessage::Touch { event } => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            // Get current room from session state
            let room_id = {
                let state = session.state.read().await;
                match &*state {
                    crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                    _ => None,
                }
            };

            if let Some(room_id) = room_id {
                if let Some(room) = state.rooms.get(&room_id) {
                    // Verify game is in Playing state
                    let room_state = room.state.read().await;
                    if !matches!(*room_state, rsphira_mp_common::types::GameState::Playing) {
                        return Ok(true); // Ignore touch events outside of game
                    }
                    drop(room_state);

                    // Forward Touch event to other players
                    let state_for_broadcast = state.clone();
                    room.broadcast(
                        S2CMessage::Touch {
                            user_id: user_id.clone(),
                            event,
                        },
                        Some(&user_id), // Exclude sender
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;
                }
            }

            Ok(true)
        }

        C2SMessage::Judge { event } => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            // Get current room from session state
            let room_id = {
                let state = session.state.read().await;
                match &*state {
                    crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                    _ => None,
                }
            };

            if let Some(room_id) = room_id {
                if let Some(room) = state.rooms.get(&room_id) {
                    // Verify game is in Playing state
                    let room_state = room.state.read().await;
                    if !matches!(*room_state, rsphira_mp_common::types::GameState::Playing) {
                        return Ok(true); // Ignore judge events outside of game
                    }
                    drop(room_state);

                    // Forward Judge event to other players
                    let state_for_broadcast = state.clone();
                    room.broadcast(
                        S2CMessage::Judge {
                            user_id: user_id.clone(),
                            event,
                        },
                        Some(&user_id), // Exclude sender
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;
                }
            }

            Ok(true)
        }

        C2SMessage::Played => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            info!("Player finished: {}", user_id);

            // Get current room from session state
            let room_id = {
                let state = session.state.read().await;
                match &*state {
                    crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                    _ => None,
                }
            };

            if let Some(room_id) = room_id {
                if let Some(room) = state.rooms.get(&room_id) {
                    // Mark player as finished
                    if let Some(mut player) = room.players.get_mut(&user_id) {
                        player.finished = true;
                    }

                    // Broadcast PlayerFinished
                    let state_for_broadcast = state.clone();
                    room.broadcast(
                        S2CMessage::PlayerFinished {
                            user_id: user_id.clone(),
                        },
                        None,
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;

                    // Check if all players are finished
                    let all_finished = room.players.iter().all(|entry| entry.value().finished);

                    if all_finished {
                        info!("All players finished in room {}", room_id);

                        // Transition to Finished state
                        let mut room_state = room.state.write().await;
                        *room_state = rsphira_mp_common::types::GameState::Finished;
                        drop(room_state);

                        // Broadcast StateChanged
                        let state_for_broadcast2 = state.clone();
                        room.broadcast(
                            S2CMessage::StateChanged {
                                new_state: rsphira_mp_common::types::GameState::Finished,
                            },
                            None,
                            move |session_id, msg| {
                                if let Some(target_session) = state_for_broadcast2.sessions.get(&session_id) {
                                    let _ = target_session.send_message(msg);
                                }
                            },
                        ).await;
                    }
                }
            }

            Ok(true)
        }

        C2SMessage::Abort => {
            let user_id = session.user_id().await
                .ok_or_else(|| anyhow::anyhow!("Not authenticated"))?;

            info!("Game aborted by user: {}", user_id);

            // Get current room from session state
            let room_id = {
                let state = session.state.read().await;
                match &*state {
                    crate::session::SessionState::InRoom { room_id } => Some(room_id.clone()),
                    _ => None,
                }
            };

            if let Some(room_id) = room_id {
                if let Some(room) = state.rooms.get(&room_id) {
                    // Check if user is owner
                    if !room.is_owner(&user_id).await {
                        conn.write_s2c(&S2CMessage::Error {
                            message: "Only room owner can abort game".to_string(),
                        }).await?;
                        return Ok(true);
                    }

                    // Transition back to SelectChart
                    let mut room_state = room.state.write().await;
                    *room_state = rsphira_mp_common::types::GameState::SelectChart;
                    drop(room_state);

                    // Reset all player ready states and finished flags
                    for mut player in room.players.iter_mut() {
                        player.ready = false;
                        player.finished = false;
                    }

                    // Broadcast StateChanged
                    let state_for_broadcast = state.clone();
                    room.broadcast(
                        S2CMessage::StateChanged {
                            new_state: rsphira_mp_common::types::GameState::SelectChart,
                        },
                        None,
                        move |session_id, msg| {
                            if let Some(target_session) = state_for_broadcast.sessions.get(&session_id) {
                                let _ = target_session.send_message(msg);
                            }
                        },
                    ).await;

                    info!("Game aborted in room {}", room_id);
                }
            }

            Ok(true)
        }
    }
}
