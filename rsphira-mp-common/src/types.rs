use std::io::{Read, Write};
use anyhow::Result;
use crate::binary::BinaryData;

/// Game state enum
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameState {
    SelectChart,
    WaitForReady,
    Playing,
    Finished,
}

impl BinaryData for GameState {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        let tag = match self {
            GameState::SelectChart => 0u8,
            GameState::WaitForReady => 1u8,
            GameState::Playing => 2u8,
            GameState::Finished => 3u8,
        };
        writer.write_all(&[tag])?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut buf = [0u8];
        reader.read_exact(&mut buf)?;
        match buf[0] {
            0 => Ok(GameState::SelectChart),
            1 => Ok(GameState::WaitForReady),
            2 => Ok(GameState::Playing),
            3 => Ok(GameState::Finished),
            _ => anyhow::bail!("Invalid game state tag: {}", buf[0]),
        }
    }
}

/// Room configuration
#[derive(Debug, Clone)]
pub struct RoomConfig {
    pub name: String,
    pub max_players: u8,
    pub password: Option<String>,
}

impl BinaryData for RoomConfig {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        self.name.encode(writer)?;
        self.max_players.encode(writer)?;
        self.password.encode(writer)?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        Ok(RoomConfig {
            name: String::decode(reader)?,
            max_players: u8::decode(reader)?,
            password: Option::<String>::decode(reader)?,
        })
    }
}

/// Touch event data
#[derive(Debug, Clone)]
pub struct TouchEvent {
    pub time: f64,
    pub x: f32,
    pub y: f32,
}

impl BinaryData for TouchEvent {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        self.time.encode(writer)?;
        self.x.encode(writer)?;
        self.y.encode(writer)?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        Ok(TouchEvent {
            time: f64::decode(reader)?,
            x: f32::decode(reader)?,
            y: f32::decode(reader)?,
        })
    }
}

/// Judge event data
#[derive(Debug, Clone)]
pub struct JudgeEvent {
    pub accuracy: u8,
    pub offset: i32,
}

impl BinaryData for JudgeEvent {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        self.accuracy.encode(writer)?;
        self.offset.encode(writer)?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        Ok(JudgeEvent {
            accuracy: u8::decode(reader)?,
            offset: i32::decode(reader)?,
        })
    }
}
