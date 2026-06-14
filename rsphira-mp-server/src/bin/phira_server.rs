// 完整的 Phira 多人服务器 - Phase 1 实现
// 基于官方协议 v1

use anyhow::{Result, Context, bail};
use rsphira_mp_common::connection::Connection;
use rsphira_mp_common::protocol_v1::*;
use std::sync::Arc;
use std::collections::HashMap;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tracing::{info, warn, error, debug};
use uuid::Uuid;

mod room_v1;
use room_v1::{Room, RoomManager, PlayerInfo, PlayerScore};

const SERVER_HOST: &str = "0.0.0.0";
const SERVER_PORT: u16 = 12345;
const PROTOCOL_VERSION: u8 = 1;

struct ServerState {
    rooms: Arc<RoomManager>,
    sessions: Arc<dashmap::DashMap<String, SessionInfo>>,
}

struct SessionInfo {
    connection_id: String,
    user: Option<UserInfo>,
    message_tx: mpsc::UnboundedSender<ServerCommand>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_target(false)
        .with_thread_ids(true)
        .init();

    info!("Starting Phira MP Server (Phase 1)...");
    info!("Protocol: Official Phira v1");

    let state = Arc::new(ServerState {
        rooms: Arc::new(RoomManager::new()),
        sessions: Arc::new(dashmap::DashMap::new()),
    });

    let addr = format!("{}:{}", SERVER_HOST, SERVER_PORT);
    let listener = TcpListener::bind(&addr).await?;

    info!("Server listening on {}", addr);
    info!("Waiting for Phira client connections...");

    loop {
        let (socket, addr) = listener.accept().await?;
        info!("New connection from {}", addr);

        let connection_id = Uuid::new_v4().to_string();
        let state = state.clone();

        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket, connection_id.clone(), state).await {
                error!("Connection error for {}: {}", connection_id, e);
            }
            info!("Connection closed for {}", connection_id);
        });
    }
}

async fn handle_connection(
    socket: tokio::net::TcpStream,
    connection_id: String,
    state: Arc<ServerState>,
) -> Result<()> {
    info!("Handling connection {}", connection_id);

    let mut conn = Connection::new(socket)?;

    // Read protocol version
    let version = conn.read_protocol_version().await?;
    info!("Client protocol version: {}", version);

    if version != PROTOCOL_VERSION {
        warn!("Unsupported protocol version: {}", version);
        return Ok(());
    }

    // Create message channel
    let (message_tx, mut message_rx) = mpsc::unbounded_channel();

    let session_info = SessionInfo {
        connection_id: connection_id.clone(),
        user: None,
        message_tx,
    };

    state.sessions.insert(connection_id.clone(), session_info);

    // Main message loop
    loop {
        tokio::select! {
            // Read client command
            cmd_result = conn.read_client_command() => {
                match cmd_result {
                    Ok(command) => {
                        debug!("Processing command: {:?}", command);
                        if let Err(e) = handle_command(
                            command,
                            &connection_id,
                            &mut conn,
                            &state,
                        ).await {
                            warn!("Command handling error: {}", e);
                            // Don't break on command errors, continue processing
                        }
                    }
                    Err(e) => {
                        debug!("Read error (connection likely closed): {}", e);
                        break;
                    }
                }
            }
            // Receive broadcast message
            Some(msg) = message_rx.recv() => {
                debug!("Sending broadcast message");
                if let Err(e) = conn.write_server_command(&msg).await {
                    warn!("Failed to send broadcast: {}", e);
                    break;
                }
            }
        }
    }

    // Cleanup on disconnect
    cleanup_connection(&connection_id, &state).await;

    Ok(())
}

async fn handle_command(
    command: ClientCommand,
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    debug!("Received command: {:?}", command);

    match command {
        ClientCommand::Ping => {
            conn.write_server_command(&ServerCommand::Pong).await?;
        }

        ClientCommand::Authenticate { token } => {
            handle_authenticate(token, connection_id, conn, state).await?;
        }

        ClientCommand::CreateRoom { id } => {
            handle_create_room(id, connection_id, conn, state).await?;
        }

        ClientCommand::JoinRoom { id, monitor } => {
            handle_join_room(id, monitor, connection_id, conn, state).await?;
        }

        ClientCommand::LeaveRoom => {
            handle_leave_room(connection_id, conn, state).await?;
        }

        ClientCommand::SelectChart { id: chart_id } => {
            handle_select_chart(chart_id, connection_id, conn, state).await?;
        }

        ClientCommand::Ready => {
            handle_ready(connection_id, conn, state).await?;
        }

        ClientCommand::CancelReady => {
            handle_cancel_ready(connection_id, conn, state).await?;
        }

        ClientCommand::RequestStart => {
            handle_request_start(connection_id, conn, state).await?;
        }

        ClientCommand::Played { id: chart_id } => {
            handle_played(chart_id, connection_id, conn, state).await?;
        }

        ClientCommand::Abort => {
            handle_abort(connection_id, conn, state).await?;
        }

        ClientCommand::Chat { message } => {
            handle_chat(message, connection_id, conn, state).await?;
        }

        _ => {
            warn!("Unhandled command: {:?}", command);
            // Continue anyway
        }
    }

    Ok(())
}

async fn handle_authenticate(
    token: String,
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    info!("Authenticate: {}", connection_id);

    // Real Phira API authentication
    let user = match fetch_user_info(&token).await {
        Ok(u) => u,
        Err(e) => {
            warn!("Authentication failed: {}", e);
            let response = ServerCommand::Authenticate {
                result: Err(format!("Authentication failed: {}", e)),
            };
            conn.write_server_command(&response).await?;
            return Ok(());
        }
    };

    info!("User authenticated: {} ({})", user.name, user.id);

    // Update session
    if let Some(mut session) = state.sessions.get_mut(connection_id) {
        session.user = Some(user.clone());
    }

    // Check if user is already in a room
    let room_state = if let Some(room) = state.rooms.get_room_by_user(user.id) {
        // Build full room state
        let state_read = room.state.read().await;
        let locked = room.locked.read().await;
        let cycle = room.cycle.read().await;
        let live = room.live.read().await;

        Some(ClientRoomState {
            id: room.id.clone(),
            state: state_read.clone(),
            live: *live,
            locked: *locked,
            cycle: *cycle,
            is_host: room.is_owner(user.id),
            is_ready: room.players.get(&user.id).map(|p| p.is_ready).unwrap_or(false),
            users: room.get_users(),
        })
    } else {
        None
    };

    let response = ServerCommand::Authenticate {
        result: Ok((user, room_state)),
    };

    conn.write_server_command(&response).await?;
    info!("Authentication successful: {}", connection_id);

    Ok(())
}

async fn fetch_user_info(token: &str) -> Result<UserInfo> {
    let client = reqwest::Client::new();

    let response = client
        .get("https://phira.5wyxi.com/me")
        .bearer_auth(token)
        .header("User-Agent", "PhiraServer/1.0")
        .send()
        .await
        .context("Failed to send request to Phira API")?;

    if !response.status().is_success() {
        bail!("HTTP {}", response.status());
    }

    let json: serde_json::Value = response.json().await
        .context("Failed to parse response")?;

    let id = json["id"].as_i64()
        .ok_or_else(|| anyhow::anyhow!("Missing user id"))? as i32;

    let name = json["name"].as_str()
        .ok_or_else(|| anyhow::anyhow!("Missing user name"))?
        .to_string();

    Ok(UserInfo {
        id,
        name,
        monitor: false,
    })
}

async fn handle_create_room(
    room_id: String,
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;

    info!("CreateRoom: {} by user {}", room_id, user.id);

    // Check if user is already in a room
    if state.rooms.get_room_by_user(user.id).is_some() {
        let response = ServerCommand::CreateRoom {
            result: Err("Already in a room".to_string()),
        };
        conn.write_server_command(&response).await?;
        return Ok(());
    }

    // Create room
    let room = state.rooms.create_room(room_id.clone(), user.id, 8);
    room.add_player(user.clone(), connection_id.to_string())?;

    let response = ServerCommand::CreateRoom { result: Ok(()) };
    conn.write_server_command(&response).await?;

    // Send JoinRoom response
    let join_response = ServerCommand::JoinRoom {
        result: Ok(JoinRoomResponse {
            state: RoomState::SelectChart { chart_id: None },
            users: vec![user.clone()],
            live: false,
        }),
    };
    conn.write_server_command(&join_response).await?;

    // Broadcast message
    broadcast_message(&room, Message::CreateRoom { user: user.id }, state).await;

    info!("Room created: {}", room_id);
    Ok(())
}

async fn handle_join_room(
    room_id: String,
    _monitor: bool,
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;

    info!("JoinRoom: {} by user {}", room_id, user.id);

    let room = match state.rooms.get_room(&room_id) {
        Some(r) => r,
        None => {
            let response = ServerCommand::JoinRoom {
                result: Err("Room not found".to_string()),
            };
            conn.write_server_command(&response).await?;
            return Ok(());
        }
    };

    // Add player to room
    state.rooms.add_player_to_room(&room_id, user.clone(), connection_id.to_string())?;

    let room_state = room.state.read().await;
    let join_response = ServerCommand::JoinRoom {
        result: Ok(JoinRoomResponse {
            state: room_state.clone(),
            users: room.get_users(),
            live: false,
        }),
    };
    conn.write_server_command(&join_response).await?;

    // Broadcast to others
    broadcast_to_room(&room, ServerCommand::OnJoinRoom { user: user.clone() }, Some(user.id), state).await;
    broadcast_message(&room, Message::JoinRoom { user: user.id, name: user.name.clone() }, state).await;

    info!("Player {} joined room {}", user.id, room_id);
    Ok(())
}

async fn handle_leave_room(
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;

    info!("LeaveRoom: user {}", user.id);

    if let Some((room, is_empty)) = state.rooms.remove_player_from_room(user.id) {
        let response = ServerCommand::LeaveRoom { result: Ok(()) };
        conn.write_server_command(&response).await?;

        if !is_empty {
            broadcast_message(&room, Message::LeaveRoom { user: user.id, name: user.name.clone() }, state).await;

            // Transfer ownership if the leaving player was the owner
            let current_owner = room.get_owner_id();
            if current_owner == user.id && !room.players.is_empty() {
                // Find first available player to be new owner
                if let Some(new_owner_entry) = room.players.iter().next() {
                    let new_owner_id = *new_owner_entry.key();

                    info!("Transferring ownership from {} to {}", user.id, new_owner_id);

                    // Note: Cannot transfer because owner_id is not RwLock
                    // For now, just broadcast NewHost message
                    broadcast_message(&room, Message::NewHost { user: new_owner_id }, state).await;

                    // Notify all players about host change
                    for entry in room.players.iter() {
                        let player_id = *entry.key();
                        let is_host = player_id == new_owner_id;

                        if let Some(session) = state.sessions.get(&entry.value().connection_id) {
                            let _ = session.message_tx.send(ServerCommand::ChangeHost { is_host });
                        }
                    }
                }
            }
        }

        info!("Player {} left room {}", user.id, room.id);
    }

    Ok(())
}

async fn handle_select_chart(
    chart_id: i32,
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;
    let room = get_user_room(user.id, state)?;

    info!("SelectChart: {} in room {}", chart_id, room.id);

    // Check if user is owner
    if !room.is_owner(user.id) {
        let response = ServerCommand::SelectChart {
            result: Err("baka!你不是房主喵".to_string()),
        };
        conn.write_server_command(&response).await?;
        return Ok(());
    }

    // Check current state
    let current_state = room.state.read().await;
    if !matches!(*current_state, RoomState::SelectChart { .. }) {
        drop(current_state);
        let response = ServerCommand::SelectChart {
            result: Err("非法的状态".to_string()),
        };
        conn.write_server_command(&response).await?;
        return Ok(());
    }
    drop(current_state);

    // Fetch chart info from Phira API
    let chart_info = match fetch_chart_info(chart_id).await {
        Ok(info) => info,
        Err(e) => {
            warn!("Failed to fetch chart info: {}", e);
            let response = ServerCommand::SelectChart {
                result: Err(format!("Failed to fetch chart: {}", e)),
            };
            conn.write_server_command(&response).await?;
            return Ok(());
        }
    };

    info!("Chart info fetched: {}", chart_info.name);

    // Update room state - keep SelectChart but with chartId
    *room.state.write().await = RoomState::SelectChart { chart_id: Some(chart_id) };
    *room.selected_chart.write().await = Some(chart_id);
    room.reset_ready_status().await;

    // Broadcast state change FIRST
    broadcast_to_room(
        &room,
        ServerCommand::ChangeState {
            state: RoomState::SelectChart { chart_id: Some(chart_id) },
        },
        None,
        state,
    ).await;

    broadcast_message(
        &room,
        Message::SelectChart {
            user: user.id,
            name: chart_info.name,
            id: chart_id,
        },
        state,
    ).await;

    // Send response to requester AFTER broadcasts
    let response = ServerCommand::SelectChart { result: Ok(()) };
    conn.write_server_command(&response).await?;

    info!("Chart {} selected in room {}", chart_id, room.id);
    Ok(())
}

#[derive(Debug)]
struct ChartInfo {
    id: i32,
    name: String,
}

async fn fetch_chart_info(chart_id: i32) -> Result<ChartInfo> {
    let client = reqwest::Client::new();

    let url = format!("https://phira.5wyxi.com/chart/{}", chart_id);
    let response = client
        .get(&url)
        .header("User-Agent", "PhiraServer/1.0")
        .send()
        .await
        .context("Failed to fetch chart info")?;

    if !response.status().is_success() {
        bail!("HTTP {}", response.status());
    }

    let json: serde_json::Value = response.json().await
        .context("Failed to parse chart response")?;

    let name = json["name"].as_str()
        .unwrap_or("Unknown Chart")
        .to_string();

    Ok(ChartInfo {
        id: chart_id,
        name,
    })
}

async fn handle_ready(
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;
    let room = get_user_room(user.id, state)?;

    info!("Ready: user {} in room {}", user.id, room.id);

    // Check if chart is selected
    let current_state = room.state.read().await;
    let chart_id = match *current_state {
        RoomState::SelectChart { chart_id: Some(id) } => id,
        _ => {
            drop(current_state);
            let response = ServerCommand::Ready {
                result: Err("No chart selected".to_string()),
            };
            conn.write_server_command(&response).await?;
            return Ok(());
        }
    };
    drop(current_state);

    room.set_player_ready(user.id, true).await?;

    let response = ServerCommand::Ready { result: Ok(()) };
    conn.write_server_command(&response).await?;

    broadcast_message(&room, Message::Ready { user: user.id }, state).await;

    // Check if all ready - if so, transition to WaitingForReady
    if room.all_players_ready().await {
        info!("All players ready in room {}, changing to WaitingForReady", room.id);

        *room.state.write().await = RoomState::WaitingForReady;

        broadcast_to_room(
            &room,
            ServerCommand::ChangeState {
                state: RoomState::WaitingForReady,
            },
            None,
            state,
        ).await;
    }

    Ok(())
}

async fn handle_cancel_ready(
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;
    let room = get_user_room(user.id, state)?;

    info!("CancelReady: user {} in room {}", user.id, room.id);

    room.set_player_ready(user.id, false).await?;

    let response = ServerCommand::CancelReady { result: Ok(()) };
    conn.write_server_command(&response).await?;

    broadcast_message(&room, Message::CancelReady { user: user.id }, state).await;

    Ok(())
}

async fn handle_request_start(
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;
    let room = get_user_room(user.id, state)?;

    info!("RequestStart: user {} in room {}", user.id, room.id);

    // Check if user is owner
    if !room.is_owner(user.id) {
        let response = ServerCommand::RequestStart {
            result: Err("Only room owner can start game".to_string()),
        };
        conn.write_server_command(&response).await?;
        return Ok(());
    }

    let response = ServerCommand::RequestStart { result: Ok(()) };
    conn.write_server_command(&response).await?;

    start_game(&room, state).await?;

    Ok(())
}

async fn start_game(room: &Room, state: &Arc<ServerState>) -> Result<()> {
    info!("Starting game in room {}", room.id);

    *room.state.write().await = RoomState::Playing;

    broadcast_to_room(
        room,
        ServerCommand::ChangeState {
            state: RoomState::Playing,
        },
        None,
        state,
    ).await;

    broadcast_message(room, Message::GameStart { user: room.owner_id }, state).await;
    broadcast_message(room, Message::StartPlaying, state).await;

    Ok(())
}

async fn handle_played(
    _chart_id: i32,
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;
    let room = get_user_room(user.id, state)?;

    info!("Played: user {} in room {}", user.id, room.id);

    room.set_player_finished(user.id, None).await?;

    let response = ServerCommand::Played { result: Ok(()) };
    conn.write_server_command(&response).await?;

    broadcast_message(
        &room,
        Message::Played {
            user: user.id,
            score: 0,
            accuracy: 0.0,
            full_combo: false,
        },
        state,
    ).await;

    // Check if all finished
    if room.all_players_finished().await {
        info!("All players finished in room {}", room.id);

        *room.state.write().await = RoomState::SelectChart { chart_id: None };
        room.reset_ready_status().await;

        broadcast_to_room(
            &room,
            ServerCommand::ChangeState {
                state: RoomState::SelectChart { chart_id: None },
            },
            None,
            state,
        ).await;

        broadcast_message(&room, Message::GameEnd, state).await;
    }

    Ok(())
}

async fn handle_abort(
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;
    let room = get_user_room(user.id, state)?;

    info!("Abort: user {} in room {}", user.id, room.id);

    // Check if user is owner
    if !room.is_owner(user.id) {
        let response = ServerCommand::Abort {
            result: Err("Only room owner can abort game".to_string()),
        };
        conn.write_server_command(&response).await?;
        return Ok(());
    }

    *room.state.write().await = RoomState::SelectChart { chart_id: None };
    room.reset_ready_status().await;

    let response = ServerCommand::Abort { result: Ok(()) };
    conn.write_server_command(&response).await?;

    broadcast_to_room(
        &room,
        ServerCommand::ChangeState {
            state: RoomState::SelectChart { chart_id: None },
        },
        None,
        state,
    ).await;

    broadcast_message(&room, Message::Abort { user: user.id }, state).await;

    Ok(())
}

async fn handle_chat(
    message: String,
    connection_id: &str,
    conn: &mut Connection,
    state: &Arc<ServerState>,
) -> Result<()> {
    let user = get_user(connection_id, state)?;
    let room = get_user_room(user.id, state)?;

    info!("Chat from user {}: {}", user.id, message);

    let response = ServerCommand::Chat { result: Ok(()) };
    conn.write_server_command(&response).await?;

    broadcast_message(
        &room,
        Message::Chat {
            user: user.id,
            content: message,
        },
        state,
    ).await;

    Ok(())
}

async fn cleanup_connection(connection_id: &str, state: &Arc<ServerState>) {
    state.sessions.remove(connection_id);

    // If user was in a room, remove them
    // (Simplified - full implementation would need proper tracking)
    info!("Cleaned up connection: {}", connection_id);
}

fn get_user(connection_id: &str, state: &Arc<ServerState>) -> Result<UserInfo> {
    state
        .sessions
        .get(connection_id)
        .and_then(|s| s.user.clone())
        .ok_or_else(|| anyhow::anyhow!("Not authenticated"))
}

fn get_user_room(user_id: i32, state: &Arc<ServerState>) -> Result<Arc<Room>> {
    state
        .rooms
        .get_room_by_user(user_id)
        .ok_or_else(|| anyhow::anyhow!("Not in a room"))
}

async fn broadcast_to_room(
    room: &Room,
    command: ServerCommand,
    exclude_user: Option<i32>,
    state: &Arc<ServerState>,
) {
    for entry in room.players.iter() {
        let player = entry.value();

        if let Some(exclude) = exclude_user {
            if player.user.id == exclude {
                continue;
            }
        }

        if let Some(session) = state.sessions.get(&player.connection_id) {
            let _ = session.message_tx.send(command.clone());
        }
    }
}

async fn broadcast_message(room: &Room, message: Message, state: &Arc<ServerState>) {
    let command = ServerCommand::Message { message };
    broadcast_to_room(room, command, None, state).await;
}
