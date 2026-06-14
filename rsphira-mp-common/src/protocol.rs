use std::io::{Read, Write};
use anyhow::{Result, bail};
use crate::binary::BinaryData;
use crate::types::{GameState, RoomConfig, TouchEvent, JudgeEvent};

/// Client to Server messages
#[derive(Debug, Clone)]
pub enum C2SMessage {
    Ping,
    Auth { token: String },
    CreateRoom { config: RoomConfig },
    JoinRoom { room_id: String },
    LeaveRoom,
    SelectChart { chart_id: String },
    Ready,
    StartGame,
    Touch { event: TouchEvent },
    Judge { event: JudgeEvent },
    Played,
    Abort,
}

impl BinaryData for C2SMessage {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        match self {
            C2SMessage::Ping => {
                writer.write_all(&[0])?;
            }
            C2SMessage::Auth { token } => {
                writer.write_all(&[1])?;
                token.encode(writer)?;
            }
            C2SMessage::CreateRoom { config } => {
                writer.write_all(&[2])?;
                config.encode(writer)?;
            }
            C2SMessage::JoinRoom { room_id } => {
                writer.write_all(&[3])?;
                room_id.encode(writer)?;
            }
            C2SMessage::LeaveRoom => {
                writer.write_all(&[4])?;
            }
            C2SMessage::SelectChart { chart_id } => {
                writer.write_all(&[5])?;
                chart_id.encode(writer)?;
            }
            C2SMessage::Ready => {
                writer.write_all(&[6])?;
            }
            C2SMessage::StartGame => {
                writer.write_all(&[7])?;
            }
            C2SMessage::Touch { event } => {
                writer.write_all(&[8])?;
                event.encode(writer)?;
            }
            C2SMessage::Judge { event } => {
                writer.write_all(&[9])?;
                event.encode(writer)?;
            }
            C2SMessage::Played => {
                writer.write_all(&[10])?;
            }
            C2SMessage::Abort => {
                writer.write_all(&[11])?;
            }
        }
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut tag = [0u8];
        reader.read_exact(&mut tag)?;

        tracing::debug!("Decoding C2S message with tag: {}", tag[0]);

        match tag[0] {
            0 => Ok(C2SMessage::Ping),
            1 => Ok(C2SMessage::Auth {
                token: String::decode(reader)?,
            }),
            2 => Ok(C2SMessage::CreateRoom {
                config: RoomConfig::decode(reader)?,
            }),
            3 => Ok(C2SMessage::JoinRoom {
                room_id: String::decode(reader)?,
            }),
            4 => Ok(C2SMessage::LeaveRoom),
            5 => Ok(C2SMessage::SelectChart {
                chart_id: String::decode(reader)?,
            }),
            6 => Ok(C2SMessage::Ready),
            7 => Ok(C2SMessage::StartGame),
            8 => Ok(C2SMessage::Touch {
                event: TouchEvent::decode(reader)?,
            }),
            9 => Ok(C2SMessage::Judge {
                event: JudgeEvent::decode(reader)?,
            }),
            10 => Ok(C2SMessage::Played),
            11 => Ok(C2SMessage::Abort),
            _ => {
                tracing::warn!("Unknown C2S message tag: {} (0x{:02x})", tag[0], tag[0]);
                bail!("Invalid C2S message tag: {}", tag[0])
            }
        }
    }
}

/// Server to Client messages
#[derive(Debug, Clone)]
pub enum S2CMessage {
    Pong,
    AuthResult { success: bool, user_id: Option<String>, nickname: Option<String> },
    RoomCreated { room_id: String },
    RoomJoined { room_id: String },
    PlayerJoined { user_id: String, nickname: String },
    PlayerLeft { user_id: String },
    PlayerReady { user_id: String },
    StateChanged { new_state: GameState },
    ChartSelected { chart_id: String },
    GameStarted { start_time: u64 },
    Touch { user_id: String, event: TouchEvent },
    Judge { user_id: String, event: JudgeEvent },
    PlayerFinished { user_id: String },
    Error { message: String },
}

impl BinaryData for S2CMessage {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        match self {
            S2CMessage::Pong => {
                writer.write_all(&[0])?;
            }
            S2CMessage::AuthResult { success, user_id, nickname } => {
                writer.write_all(&[1])?;
                success.encode(writer)?;
                user_id.encode(writer)?;
                nickname.encode(writer)?;
            }
            S2CMessage::RoomCreated { room_id } => {
                writer.write_all(&[2])?;
                room_id.encode(writer)?;
            }
            S2CMessage::RoomJoined { room_id } => {
                writer.write_all(&[3])?;
                room_id.encode(writer)?;
            }
            S2CMessage::PlayerJoined { user_id, nickname } => {
                writer.write_all(&[4])?;
                user_id.encode(writer)?;
                nickname.encode(writer)?;
            }
            S2CMessage::PlayerLeft { user_id } => {
                writer.write_all(&[5])?;
                user_id.encode(writer)?;
            }
            S2CMessage::PlayerReady { user_id } => {
                writer.write_all(&[6])?;
                user_id.encode(writer)?;
            }
            S2CMessage::StateChanged { new_state } => {
                writer.write_all(&[7])?;
                new_state.encode(writer)?;
            }
            S2CMessage::ChartSelected { chart_id } => {
                writer.write_all(&[8])?;
                chart_id.encode(writer)?;
            }
            S2CMessage::GameStarted { start_time } => {
                writer.write_all(&[9])?;
                start_time.encode(writer)?;
            }
            S2CMessage::Touch { user_id, event } => {
                writer.write_all(&[10])?;
                user_id.encode(writer)?;
                event.encode(writer)?;
            }
            S2CMessage::Judge { user_id, event } => {
                writer.write_all(&[11])?;
                user_id.encode(writer)?;
                event.encode(writer)?;
            }
            S2CMessage::PlayerFinished { user_id } => {
                writer.write_all(&[12])?;
                user_id.encode(writer)?;
            }
            S2CMessage::Error { message } => {
                writer.write_all(&[13])?;
                message.encode(writer)?;
            }
        }
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut tag = [0u8];
        reader.read_exact(&mut tag)?;

        match tag[0] {
            0 => Ok(S2CMessage::Pong),
            1 => Ok(S2CMessage::AuthResult {
                success: bool::decode(reader)?,
                user_id: Option::<String>::decode(reader)?,
                nickname: Option::<String>::decode(reader)?,
            }),
            2 => Ok(S2CMessage::RoomCreated {
                room_id: String::decode(reader)?,
            }),
            3 => Ok(S2CMessage::RoomJoined {
                room_id: String::decode(reader)?,
            }),
            4 => Ok(S2CMessage::PlayerJoined {
                user_id: String::decode(reader)?,
                nickname: String::decode(reader)?,
            }),
            5 => Ok(S2CMessage::PlayerLeft {
                user_id: String::decode(reader)?,
            }),
            6 => Ok(S2CMessage::PlayerReady {
                user_id: String::decode(reader)?,
            }),
            7 => Ok(S2CMessage::StateChanged {
                new_state: GameState::decode(reader)?,
            }),
            8 => Ok(S2CMessage::ChartSelected {
                chart_id: String::decode(reader)?,
            }),
            9 => Ok(S2CMessage::GameStarted {
                start_time: u64::decode(reader)?,
            }),
            10 => Ok(S2CMessage::Touch {
                user_id: String::decode(reader)?,
                event: TouchEvent::decode(reader)?,
            }),
            11 => Ok(S2CMessage::Judge {
                user_id: String::decode(reader)?,
                event: JudgeEvent::decode(reader)?,
            }),
            12 => Ok(S2CMessage::PlayerFinished {
                user_id: String::decode(reader)?,
            }),
            13 => Ok(S2CMessage::Error {
                message: String::decode(reader)?,
            }),
            _ => bail!("Invalid S2C message tag: {}", tag[0]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_c2s_ping_roundtrip() {
        let msg = C2SMessage::Ping;
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();

        let decoded = C2SMessage::decode(&mut &buf[..]).unwrap();
        match decoded {
            C2SMessage::Ping => {}
            _ => panic!("Expected Ping"),
        }
    }

    #[test]
    fn test_c2s_auth_roundtrip() {
        let msg = C2SMessage::Auth {
            token: "test-token-123".to_string(),
        };
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();

        let decoded = C2SMessage::decode(&mut &buf[..]).unwrap();
        match decoded {
            C2SMessage::Auth { token } => {
                assert_eq!(token, "test-token-123");
            }
            _ => panic!("Expected Auth"),
        }
    }

    #[test]
    fn test_s2c_pong_roundtrip() {
        let msg = S2CMessage::Pong;
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();

        let decoded = S2CMessage::decode(&mut &buf[..]).unwrap();
        match decoded {
            S2CMessage::Pong => {}
            _ => panic!("Expected Pong"),
        }
    }

    #[test]
    fn test_s2c_auth_result_roundtrip() {
        let msg = S2CMessage::AuthResult {
            success: true,
            user_id: Some("user123".to_string()),
            nickname: Some("Player1".to_string()),
        };
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();

        let decoded = S2CMessage::decode(&mut &buf[..]).unwrap();
        match decoded {
            S2CMessage::AuthResult { success, user_id, nickname } => {
                assert!(success);
                assert_eq!(user_id, Some("user123".to_string()));
                assert_eq!(nickname, Some("Player1".to_string()));
            }
            _ => panic!("Expected AuthResult"),
        }
    }
}
