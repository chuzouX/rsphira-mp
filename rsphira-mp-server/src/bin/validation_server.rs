// 最小验证服务器 - 测试 Phira 官方协议
// 仅实现: Ping/Pong, Authenticate, CreateRoom, JoinRoom

use anyhow::{Result, Context};
use rsphira_mp_common::connection::Connection;
use rsphira_mp_common::protocol_v1::*;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::{info, warn, error, debug};
use tracing_subscriber;
use uuid::Uuid;

const SERVER_HOST: &str = "0.0.0.0";
const SERVER_PORT: u16 = 12345;
const PROTOCOL_VERSION: u8 = 1;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_target(false)
        .with_thread_ids(true)
        .init();

    info!("Starting rsphira-mp validation server...");
    info!("Protocol: Phira Official v1");

    let addr = format!("{}:{}", SERVER_HOST, SERVER_PORT);
    let listener = TcpListener::bind(&addr).await
        .context("Failed to bind TCP listener")?;

    info!("Validation server listening on {}", addr);

    loop {
        let (socket, addr) = listener.accept().await?;
        info!("New connection from {}", addr);

        let session_id = Uuid::new_v4();
        info!("Session created: {}", session_id);

        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket, session_id).await {
                error!("Connection error for {}: {}", session_id, e);
            }
            info!("Connection closed for {}", session_id);
        });
    }
}

async fn handle_connection(
    socket: tokio::net::TcpStream,
    session_id: Uuid,
) -> Result<()> {
    info!("Handling connection for session {}", session_id);

    let mut conn = Connection::new(socket)?;

    // Step 1: Read protocol version
    let version = conn.read_protocol_version().await?;
    info!("Client protocol version: {}", version);

    if version != PROTOCOL_VERSION {
        warn!("Unsupported protocol version: {} (expected: {})", version, PROTOCOL_VERSION);
        return Ok(()); // Close connection
    }

    // Step 2: Handle commands
    let mut authenticated = false;
    let mut user_info: Option<UserInfo> = None;

    loop {
        // Read client command
        let command = match conn.read_client_command().await {
            Ok(cmd) => cmd,
            Err(e) => {
                warn!("Failed to read command: {}", e);
                break;
            }
        };

        debug!("Received command: {:?}", command);

        // Handle command
        match command {
            ClientCommand::Ping => {
                info!("Ping from {}", session_id);
                conn.write_server_command(&ServerCommand::Pong).await?;
                info!("Pong sent to {}", session_id);
            }

            ClientCommand::Authenticate { token } => {
                info!("Authenticate request from {}: token={}", session_id, token);

                // Mock authentication (for validation)
                let mock_user = UserInfo {
                    id: 12345,
                    name: "TestUser".to_string(),
                    monitor: false,
                };

                authenticated = true;
                user_info = Some(mock_user.clone());

                let response = ServerCommand::Authenticate {
                    result: Ok((mock_user, None)),
                };

                conn.write_server_command(&response).await?;
                info!("Authentication successful for {}", session_id);
            }

            ClientCommand::CreateRoom { id } => {
                if !authenticated {
                    warn!("CreateRoom rejected: not authenticated");
                    let response = ServerCommand::CreateRoom {
                        result: Err("Not authenticated".to_string()),
                    };
                    conn.write_server_command(&response).await?;
                    continue;
                }

                info!("CreateRoom request: {}", id);

                // Mock success
                let response = ServerCommand::CreateRoom {
                    result: Ok(()),
                };
                conn.write_server_command(&response).await?;
                info!("Room created: {}", id);
            }

            ClientCommand::JoinRoom { id, monitor } => {
                if !authenticated {
                    warn!("JoinRoom rejected: not authenticated");
                    let response = ServerCommand::JoinRoom {
                        result: Err("Not authenticated".to_string()),
                    };
                    conn.write_server_command(&response).await?;
                    continue;
                }

                info!("JoinRoom request: {} (monitor: {})", id, monitor);

                // Mock response
                let mock_response = JoinRoomResponse {
                    state: RoomState::SelectChart { chart_id: None },
                    users: vec![user_info.clone().unwrap()],
                    live: false,
                };

                let response = ServerCommand::JoinRoom {
                    result: Ok(mock_response),
                };
                conn.write_server_command(&response).await?;
                info!("JoinRoom successful for {}", session_id);
            }

            ClientCommand::Chat { message } => {
                info!("Chat from {}: {}", session_id, message);

                let response = ServerCommand::Chat {
                    result: Ok(()),
                };
                conn.write_server_command(&response).await?;
            }

            _ => {
                warn!("Unhandled command: {:?}", command);
                // Continue anyway for validation
            }
        }
    }

    Ok(())
}
