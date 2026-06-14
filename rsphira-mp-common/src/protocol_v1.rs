// Phira 官方协议实现 v1
// 基于: https://github.com/chuzouX/phira-mp-nodejsver

use std::io::{Read, Write};
use anyhow::{Result, bail, Context};

use crate::binary::BinaryData;

/// 客户端命令类型
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientCommandType {
    Ping = 0,
    Authenticate = 1,
    Chat = 2,
    Touches = 3,
    Judges = 4,
    CreateRoom = 5,
    JoinRoom = 6,
    LeaveRoom = 7,
    LockRoom = 8,
    CycleRoom = 9,
    SelectChart = 10,
    RequestStart = 11,
    Ready = 12,
    CancelReady = 13,
    Played = 14,
    Abort = 15,
    GameResult = 16,
}

/// 服务器命令类型
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerCommandType {
    Pong = 0,
    Authenticate = 1,
    Chat = 2,
    Touches = 3,
    Judges = 4,
    Message = 5,
    ChangeState = 6,
    ChangeHost = 7,
    CreateRoom = 8,
    JoinRoom = 9,
    OnJoinRoom = 10,
    LeaveRoom = 11,
    LockRoom = 12,
    CycleRoom = 13,
    SelectChart = 14,
    RequestStart = 15,
    Ready = 16,
    CancelReady = 17,
    Played = 18,
    Abort = 19,
}

/// 用户信息
#[derive(Debug, Clone)]
pub struct UserInfo {
    pub id: i32,
    pub name: String,
    pub monitor: bool,
}

impl BinaryData for UserInfo {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        self.id.encode(writer)?;
        self.name.encode(writer)?;
        self.monitor.encode(writer)?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        Ok(UserInfo {
            id: i32::decode(reader)?,
            name: String::decode(reader)?,
            monitor: bool::decode(reader)?,
        })
    }
}

/// 房间状态
#[derive(Debug, Clone)]
pub enum RoomState {
    SelectChart { chart_id: Option<i32> },
    WaitingForReady,
    Playing,
}

impl BinaryData for RoomState {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        match self {
            RoomState::SelectChart { chart_id } => {
                writer.write_all(&[0])?;
                chart_id.encode(writer)?;
            }
            RoomState::WaitingForReady => {
                writer.write_all(&[1])?;
            }
            RoomState::Playing => {
                writer.write_all(&[2])?;
            }
        }
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut tag = [0u8];
        reader.read_exact(&mut tag)?;

        match tag[0] {
            0 => Ok(RoomState::SelectChart {
                chart_id: Option::<i32>::decode(reader)?,
            }),
            1 => Ok(RoomState::WaitingForReady),
            2 => Ok(RoomState::Playing),
            _ => bail!("Invalid RoomState tag: {}", tag[0]),
        }
    }
}

/// 客户端房间状态
#[derive(Debug, Clone)]
pub struct ClientRoomState {
    pub id: String,
    pub state: RoomState,
    pub live: bool,
    pub locked: bool,
    pub cycle: bool,
    pub is_host: bool,
    pub is_ready: bool,
    pub users: Vec<UserInfo>,
}

impl BinaryData for ClientRoomState {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        self.id.encode(writer)?;
        self.state.encode(writer)?;
        self.live.encode(writer)?;
        self.locked.encode(writer)?;
        self.cycle.encode(writer)?;
        self.is_host.encode(writer)?;
        self.is_ready.encode(writer)?;

        // Encode users as array
        (self.users.len() as u64).encode(writer)?;
        for user in &self.users {
            user.encode(writer)?;
        }

        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let id = String::decode(reader)?;
        let state = RoomState::decode(reader)?;
        let live = bool::decode(reader)?;
        let locked = bool::decode(reader)?;
        let cycle = bool::decode(reader)?;
        let is_host = bool::decode(reader)?;
        let is_ready = bool::decode(reader)?;

        // Decode users array
        let user_count = u64::decode(reader)? as usize;
        let mut users = Vec::with_capacity(user_count);
        for _ in 0..user_count {
            users.push(UserInfo::decode(reader)?);
        }

        Ok(ClientRoomState {
            id,
            state,
            live,
            locked,
            cycle,
            is_host,
            is_ready,
            users,
        })
    }
}

/// 加入房间响应
#[derive(Debug, Clone)]
pub struct JoinRoomResponse {
    pub state: RoomState,
    pub users: Vec<UserInfo>,
    pub live: bool,
}

impl BinaryData for JoinRoomResponse {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        self.state.encode(writer)?;

        // Encode users array
        (self.users.len() as u64).encode(writer)?;
        for user in &self.users {
            user.encode(writer)?;
        }

        self.live.encode(writer)?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let state = RoomState::decode(reader)?;

        let user_count = u64::decode(reader)? as usize;
        let mut users = Vec::with_capacity(user_count);
        for _ in 0..user_count {
            users.push(UserInfo::decode(reader)?);
        }

        let live = bool::decode(reader)?;

        Ok(JoinRoomResponse {
            state,
            users,
            live,
        })
    }
}

/// 客户端命令
#[derive(Debug, Clone)]
pub enum ClientCommand {
    Ping,
    Authenticate { token: String },
    Chat { message: String },
    Touches { data: Vec<u8> },
    Judges { data: Vec<u8> },
    CreateRoom { id: String },
    JoinRoom { id: String, monitor: bool },
    LeaveRoom,
    LockRoom { lock: bool },
    CycleRoom { cycle: bool },
    SelectChart { id: i32 },
    RequestStart,
    Ready,
    CancelReady,
    Played { id: i32 },
    Abort,
    GameResult {
        score: i32,
        accuracy: f32,
        perfect: i32,
        good: i32,
        bad: i32,
        miss: i32,
        max_combo: i32,
    },
}

impl BinaryData for ClientCommand {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        match self {
            ClientCommand::Ping => {
                writer.write_all(&[ClientCommandType::Ping as u8])?;
            }
            ClientCommand::Authenticate { token } => {
                writer.write_all(&[ClientCommandType::Authenticate as u8])?;
                token.encode(writer)?;
            }
            ClientCommand::Chat { message } => {
                writer.write_all(&[ClientCommandType::Chat as u8])?;
                message.encode(writer)?;
            }
            ClientCommand::Touches { data } => {
                writer.write_all(&[ClientCommandType::Touches as u8])?;
                writer.write_all(data)?;
            }
            ClientCommand::Judges { data } => {
                writer.write_all(&[ClientCommandType::Judges as u8])?;
                writer.write_all(data)?;
            }
            ClientCommand::CreateRoom { id } => {
                writer.write_all(&[ClientCommandType::CreateRoom as u8])?;
                id.encode(writer)?;
            }
            ClientCommand::JoinRoom { id, monitor } => {
                writer.write_all(&[ClientCommandType::JoinRoom as u8])?;
                id.encode(writer)?;
                monitor.encode(writer)?;
            }
            ClientCommand::LeaveRoom => {
                writer.write_all(&[ClientCommandType::LeaveRoom as u8])?;
            }
            ClientCommand::LockRoom { lock } => {
                writer.write_all(&[ClientCommandType::LockRoom as u8])?;
                lock.encode(writer)?;
            }
            ClientCommand::CycleRoom { cycle } => {
                writer.write_all(&[ClientCommandType::CycleRoom as u8])?;
                cycle.encode(writer)?;
            }
            ClientCommand::SelectChart { id } => {
                writer.write_all(&[ClientCommandType::SelectChart as u8])?;
                id.encode(writer)?;
            }
            ClientCommand::RequestStart => {
                writer.write_all(&[ClientCommandType::RequestStart as u8])?;
            }
            ClientCommand::Ready => {
                writer.write_all(&[ClientCommandType::Ready as u8])?;
            }
            ClientCommand::CancelReady => {
                writer.write_all(&[ClientCommandType::CancelReady as u8])?;
            }
            ClientCommand::Played { id } => {
                writer.write_all(&[ClientCommandType::Played as u8])?;
                id.encode(writer)?;
            }
            ClientCommand::Abort => {
                writer.write_all(&[ClientCommandType::Abort as u8])?;
            }
            ClientCommand::GameResult {
                score,
                accuracy,
                perfect,
                good,
                bad,
                miss,
                max_combo,
            } => {
                writer.write_all(&[ClientCommandType::GameResult as u8])?;
                score.encode(writer)?;
                accuracy.encode(writer)?;
                perfect.encode(writer)?;
                good.encode(writer)?;
                bad.encode(writer)?;
                miss.encode(writer)?;
                max_combo.encode(writer)?;
            }
        }
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut tag = [0u8];
        reader.read_exact(&mut tag)?;

        match tag[0] {
            0 => Ok(ClientCommand::Ping),
            1 => Ok(ClientCommand::Authenticate {
                token: String::decode(reader)?,
            }),
            2 => Ok(ClientCommand::Chat {
                message: String::decode(reader)?,
            }),
            3 => {
                // Read remaining bytes as Touches data
                let mut data = Vec::new();
                reader.read_to_end(&mut data)?;
                Ok(ClientCommand::Touches { data })
            }
            4 => {
                // Read remaining bytes as Judges data
                let mut data = Vec::new();
                reader.read_to_end(&mut data)?;
                Ok(ClientCommand::Judges { data })
            }
            5 => Ok(ClientCommand::CreateRoom {
                id: String::decode(reader)?,
            }),
            6 => Ok(ClientCommand::JoinRoom {
                id: String::decode(reader)?,
                monitor: bool::decode(reader)?,
            }),
            7 => Ok(ClientCommand::LeaveRoom),
            8 => Ok(ClientCommand::LockRoom {
                lock: bool::decode(reader)?,
            }),
            9 => Ok(ClientCommand::CycleRoom {
                cycle: bool::decode(reader)?,
            }),
            10 => Ok(ClientCommand::SelectChart {
                id: i32::decode(reader)?,
            }),
            11 => Ok(ClientCommand::RequestStart),
            12 => Ok(ClientCommand::Ready),
            13 => Ok(ClientCommand::CancelReady),
            14 => Ok(ClientCommand::Played {
                id: i32::decode(reader)?,
            }),
            15 => Ok(ClientCommand::Abort),
            16 => Ok(ClientCommand::GameResult {
                score: i32::decode(reader)?,
                accuracy: f32::decode(reader)?,
                perfect: i32::decode(reader)?,
                good: i32::decode(reader)?,
                bad: i32::decode(reader)?,
                miss: i32::decode(reader)?,
                max_combo: i32::decode(reader)?,
            }),
            _ => bail!("Invalid ClientCommand tag: {}", tag[0]),
        }
    }
}

/// 消息类型
#[derive(Debug, Clone)]
pub enum Message {
    Chat { user: i32, content: String },
    CreateRoom { user: i32 },
    JoinRoom { user: i32, name: String },
    LeaveRoom { user: i32, name: String },
    NewHost { user: i32 },
    SelectChart { user: i32, name: String, id: i32 },
    GameStart { user: i32 },
    Ready { user: i32 },
    CancelReady { user: i32 },
    CancelGame { user: i32 },
    StartPlaying,
    Played { user: i32, score: i32, accuracy: f32, full_combo: bool },
    GameEnd,
    Abort { user: i32 },
    LockRoom { lock: bool },
    CycleRoom { cycle: bool },
}

impl BinaryData for Message {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        match self {
            Message::Chat { user, content } => {
                writer.write_all(&[0])?;
                user.encode(writer)?;
                content.encode(writer)?;
            }
            Message::CreateRoom { user } => {
                writer.write_all(&[1])?;
                user.encode(writer)?;
            }
            Message::JoinRoom { user, name } => {
                writer.write_all(&[2])?;
                user.encode(writer)?;
                name.encode(writer)?;
            }
            Message::LeaveRoom { user, name } => {
                writer.write_all(&[3])?;
                user.encode(writer)?;
                name.encode(writer)?;
            }
            Message::NewHost { user } => {
                writer.write_all(&[4])?;
                user.encode(writer)?;
            }
            Message::SelectChart { user, name, id } => {
                writer.write_all(&[5])?;
                user.encode(writer)?;
                name.encode(writer)?;
                id.encode(writer)?;
            }
            Message::GameStart { user } => {
                writer.write_all(&[6])?;
                user.encode(writer)?;
            }
            Message::Ready { user } => {
                writer.write_all(&[7])?;
                user.encode(writer)?;
            }
            Message::CancelReady { user } => {
                writer.write_all(&[8])?;
                user.encode(writer)?;
            }
            Message::CancelGame { user } => {
                writer.write_all(&[9])?;
                user.encode(writer)?;
            }
            Message::StartPlaying => {
                writer.write_all(&[10])?;
            }
            Message::Played { user, score, accuracy, full_combo } => {
                writer.write_all(&[11])?;
                user.encode(writer)?;
                score.encode(writer)?;
                accuracy.encode(writer)?;
                full_combo.encode(writer)?;
            }
            Message::GameEnd => {
                writer.write_all(&[12])?;
            }
            Message::Abort { user } => {
                writer.write_all(&[13])?;
                user.encode(writer)?;
            }
            Message::LockRoom { lock } => {
                writer.write_all(&[14])?;
                lock.encode(writer)?;
            }
            Message::CycleRoom { cycle } => {
                writer.write_all(&[15])?;
                cycle.encode(writer)?;
            }
        }
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut tag = [0u8];
        reader.read_exact(&mut tag)?;

        match tag[0] {
            0 => Ok(Message::Chat {
                user: i32::decode(reader)?,
                content: String::decode(reader)?,
            }),
            1 => Ok(Message::CreateRoom {
                user: i32::decode(reader)?,
            }),
            2 => Ok(Message::JoinRoom {
                user: i32::decode(reader)?,
                name: String::decode(reader)?,
            }),
            3 => Ok(Message::LeaveRoom {
                user: i32::decode(reader)?,
                name: String::decode(reader)?,
            }),
            4 => Ok(Message::NewHost {
                user: i32::decode(reader)?,
            }),
            5 => Ok(Message::SelectChart {
                user: i32::decode(reader)?,
                name: String::decode(reader)?,
                id: i32::decode(reader)?,
            }),
            6 => Ok(Message::GameStart {
                user: i32::decode(reader)?,
            }),
            7 => Ok(Message::Ready {
                user: i32::decode(reader)?,
            }),
            8 => Ok(Message::CancelReady {
                user: i32::decode(reader)?,
            }),
            9 => Ok(Message::CancelGame {
                user: i32::decode(reader)?,
            }),
            10 => Ok(Message::StartPlaying),
            11 => Ok(Message::Played {
                user: i32::decode(reader)?,
                score: i32::decode(reader)?,
                accuracy: f32::decode(reader)?,
                full_combo: bool::decode(reader)?,
            }),
            12 => Ok(Message::GameEnd),
            13 => Ok(Message::Abort {
                user: i32::decode(reader)?,
            }),
            14 => Ok(Message::LockRoom {
                lock: bool::decode(reader)?,
            }),
            15 => Ok(Message::CycleRoom {
                cycle: bool::decode(reader)?,
            }),
            _ => bail!("Invalid Message tag: {}", tag[0]),
        }
    }
}

/// 服务器命令
#[derive(Debug, Clone)]
pub enum ServerCommand {
    Pong,
    Authenticate {
        result: std::result::Result<(UserInfo, Option<ClientRoomState>), String>,
    },
    Chat { result: std::result::Result<(), String> },
    Touches { player: i32, frames: Vec<u8> },
    Judges { player: i32, judges: Vec<u8> },
    Message { message: Message },
    ChangeState { state: RoomState },
    ChangeHost { is_host: bool },
    CreateRoom { result: std::result::Result<(), String> },
    JoinRoom { result: std::result::Result<JoinRoomResponse, String> },
    OnJoinRoom { user: UserInfo },
    LeaveRoom { result: std::result::Result<(), String> },
    LockRoom { result: std::result::Result<(), String> },
    CycleRoom { result: std::result::Result<(), String> },
    SelectChart { result: std::result::Result<(), String> },
    RequestStart { result: std::result::Result<(), String> },
    Ready { result: std::result::Result<(), String> },
    CancelReady { result: std::result::Result<(), String> },
    Played { result: std::result::Result<(), String> },
    Abort { result: std::result::Result<(), String> },
}

impl BinaryData for ServerCommand {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        match self {
            ServerCommand::Pong => {
                writer.write_all(&[ServerCommandType::Pong as u8])?;
            }
            ServerCommand::Authenticate { result } => {
                writer.write_all(&[ServerCommandType::Authenticate as u8])?;
                match result {
                    Ok((user, room)) => {
                        true.encode(writer)?;
                        user.encode(writer)?;
                        room.encode(writer)?;
                    }
                    Err(err) => {
                        false.encode(writer)?;
                        err.encode(writer)?;
                    }
                }
            }
            ServerCommand::Chat { result } |
            ServerCommand::CreateRoom { result } |
            ServerCommand::LeaveRoom { result } |
            ServerCommand::LockRoom { result } |
            ServerCommand::CycleRoom { result } |
            ServerCommand::SelectChart { result } |
            ServerCommand::RequestStart { result } |
            ServerCommand::Ready { result } |
            ServerCommand::CancelReady { result } |
            ServerCommand::Played { result } |
            ServerCommand::Abort { result } => {
                // Encode command type first
                let cmd_type = match self {
                    ServerCommand::Chat { .. } => ServerCommandType::Chat,
                    ServerCommand::CreateRoom { .. } => ServerCommandType::CreateRoom,
                    ServerCommand::LeaveRoom { .. } => ServerCommandType::LeaveRoom,
                    ServerCommand::LockRoom { .. } => ServerCommandType::LockRoom,
                    ServerCommand::CycleRoom { .. } => ServerCommandType::CycleRoom,
                    ServerCommand::SelectChart { .. } => ServerCommandType::SelectChart,
                    ServerCommand::RequestStart { .. } => ServerCommandType::RequestStart,
                    ServerCommand::Ready { .. } => ServerCommandType::Ready,
                    ServerCommand::CancelReady { .. } => ServerCommandType::CancelReady,
                    ServerCommand::Played { .. } => ServerCommandType::Played,
                    ServerCommand::Abort { .. } => ServerCommandType::Abort,
                    _ => unreachable!(),
                };
                writer.write_all(&[cmd_type as u8])?;

                // Encode Result<(), String>
                match result {
                    Ok(()) => {
                        true.encode(writer)?;
                        // () has no payload
                    }
                    Err(err) => {
                        false.encode(writer)?;
                        err.encode(writer)?;
                    }
                }
            }
            ServerCommand::JoinRoom { result } => {
                writer.write_all(&[ServerCommandType::JoinRoom as u8])?;
                match result {
                    Ok(response) => {
                        true.encode(writer)?;
                        response.encode(writer)?;
                    }
                    Err(err) => {
                        false.encode(writer)?;
                        err.encode(writer)?;
                    }
                }
            }
            ServerCommand::Message { message } => {
                writer.write_all(&[ServerCommandType::Message as u8])?;
                message.encode(writer)?;
            }
            ServerCommand::ChangeState { state } => {
                writer.write_all(&[ServerCommandType::ChangeState as u8])?;
                state.encode(writer)?;
            }
            ServerCommand::ChangeHost { is_host } => {
                writer.write_all(&[ServerCommandType::ChangeHost as u8])?;
                is_host.encode(writer)?;
            }
            ServerCommand::OnJoinRoom { user } => {
                writer.write_all(&[ServerCommandType::OnJoinRoom as u8])?;
                user.encode(writer)?;
            }
            ServerCommand::Touches { player, frames } => {
                writer.write_all(&[ServerCommandType::Touches as u8])?;
                player.encode(writer)?;
                writer.write_all(frames)?;
            }
            ServerCommand::Judges { player, judges } => {
                writer.write_all(&[ServerCommandType::Judges as u8])?;
                player.encode(writer)?;
                writer.write_all(judges)?;
            }
        }
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut tag = [0u8];
        reader.read_exact(&mut tag)?;

        match tag[0] {
            0 => Ok(ServerCommand::Pong),
            1 => {
                let success = bool::decode(reader)?;
                let result = if success {
                    let user = UserInfo::decode(reader)?;
                    let room = Option::<ClientRoomState>::decode(reader)?;
                    Ok((user, room))
                } else {
                    Err(String::decode(reader)?)
                };
                Ok(ServerCommand::Authenticate { result })
            }
            2 => {
                let success = bool::decode(reader)?;
                let result = if success {
                    Ok(())
                } else {
                    Err(String::decode(reader)?)
                };
                Ok(ServerCommand::Chat { result })
            }
            3 => {
                let player = i32::decode(reader)?;
                let mut frames = Vec::new();
                reader.read_to_end(&mut frames)?;
                Ok(ServerCommand::Touches { player, frames })
            }
            4 => {
                let player = i32::decode(reader)?;
                let mut judges = Vec::new();
                reader.read_to_end(&mut judges)?;
                Ok(ServerCommand::Judges { player, judges })
            }
            5 => Ok(ServerCommand::Message {
                message: Message::decode(reader)?,
            }),
            6 => Ok(ServerCommand::ChangeState {
                state: RoomState::decode(reader)?,
            }),
            7 => Ok(ServerCommand::ChangeHost {
                is_host: bool::decode(reader)?,
            }),
            8..=19 => {
                // All remaining commands have Result<(), String> or Result<T, String>
                let success = bool::decode(reader)?;

                match tag[0] {
                    8 => Ok(ServerCommand::CreateRoom {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    9 => {
                        let result = if success {
                            Ok(JoinRoomResponse::decode(reader)?)
                        } else {
                            Err(String::decode(reader)?)
                        };
                        Ok(ServerCommand::JoinRoom { result })
                    }
                    10 => Ok(ServerCommand::OnJoinRoom {
                        user: UserInfo::decode(reader)?,
                    }),
                    11 => Ok(ServerCommand::LeaveRoom {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    12 => Ok(ServerCommand::LockRoom {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    13 => Ok(ServerCommand::CycleRoom {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    14 => Ok(ServerCommand::SelectChart {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    15 => Ok(ServerCommand::RequestStart {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    16 => Ok(ServerCommand::Ready {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    17 => Ok(ServerCommand::CancelReady {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    18 => Ok(ServerCommand::Played {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    19 => Ok(ServerCommand::Abort {
                        result: if success { Ok(()) } else { Err(String::decode(reader)?) },
                    }),
                    _ => unreachable!(),
                }
            }
            _ => bail!("Invalid ServerCommand tag: {}", tag[0]),
        }
    }
}

