use tokio::net::TcpStream;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use anyhow::{Result, Context, bail};
use std::io::Cursor;
use crate::binary::{BinaryData, write_uleb128};
use crate::protocol::{C2SMessage, S2CMessage};
use crate::protocol_v1::{ClientCommand, ServerCommand};

const MAX_MESSAGE_SIZE: usize = 2 * 1024 * 1024; // 2MB limit

/// TCP connection wrapper that handles framing and message encoding/decoding
pub struct Connection {
    stream: TcpStream,
}

impl Connection {
    /// Create a new connection from a TCP stream
    pub fn new(stream: TcpStream) -> Result<Self> {
        // Disable Nagle's algorithm for low latency
        stream.set_nodelay(true)
            .context("Failed to set TCP_NODELAY")?;

        Ok(Connection { stream })
    }

    /// Read protocol version (first byte sent by client)
    pub async fn read_protocol_version(&mut self) -> Result<u8> {
        let mut version = [0u8; 1];
        self.stream.read_exact(&mut version).await
            .context("Failed to read protocol version")?;
        Ok(version[0])
    }

    /// Read a C2S message from the connection (server-side)
    pub async fn read_c2s(&mut self) -> Result<C2SMessage> {
        let data = self.read_frame().await?;

        // Debug: log all bytes if small message
        if data.len() <= 100 {
            tracing::debug!("Received {} bytes: {:02x?}", data.len(), data);
        } else {
            tracing::debug!("Received {} bytes: {:02x?}...", data.len(), &data[..20]);
        }

        let mut cursor = Cursor::new(data);
        C2SMessage::decode(&mut cursor)
            .context("Failed to decode C2S message")
    }

    /// Write an S2C message to the connection (server-side)
    pub async fn write_s2c(&mut self, msg: &S2CMessage) -> Result<()> {
        let mut data = Vec::new();
        msg.encode(&mut data)
            .context("Failed to encode S2C message")?;

        self.write_frame(&data).await
    }

    /// Write a C2S message to the connection (client-side)
    pub async fn write_c2s(&mut self, msg: &C2SMessage) -> Result<()> {
        let mut data = Vec::new();
        msg.encode(&mut data)
            .context("Failed to encode C2S message")?;

        self.write_frame(&data).await
    }

    /// Read an S2C message from the connection (client-side)
    pub async fn read_s2c(&mut self) -> Result<S2CMessage> {
        let data = self.read_frame().await?;
        let mut cursor = Cursor::new(data);
        S2CMessage::decode(&mut cursor)
            .context("Failed to decode S2C message")
    }

    /// Read a ClientCommand from the connection (server-side, v1 protocol)
    pub async fn read_client_command(&mut self) -> Result<ClientCommand> {
        let data = self.read_frame().await?;

        // Debug: log all bytes if small message
        if data.len() <= 100 {
            tracing::debug!("Received {} bytes: {:02x?}", data.len(), data);
        } else {
            tracing::debug!("Received {} bytes: {:02x?}...", data.len(), &data[..20]);
        }

        let mut cursor = Cursor::new(data);
        ClientCommand::decode(&mut cursor)
            .context("Failed to decode ClientCommand")
    }

    /// Write a ServerCommand to the connection (server-side, v1 protocol)
    pub async fn write_server_command(&mut self, cmd: &ServerCommand) -> Result<()> {
        let mut data = Vec::new();
        cmd.encode(&mut data)
            .context("Failed to encode ServerCommand")?;

        self.write_frame(&data).await
    }

    /// Read a framed message (length-prefixed with ULEB128)
    async fn read_frame(&mut self) -> Result<Vec<u8>> {
        // Read length prefix
        let length = self.read_uleb128_async().await
            .context("Failed to read message length")?;

        if length > MAX_MESSAGE_SIZE as u64 {
            bail!("Message too large: {} bytes (max {})", length, MAX_MESSAGE_SIZE);
        }

        // Read message data
        let mut data = vec![0u8; length as usize];
        self.stream.read_exact(&mut data).await
            .context("Failed to read message data")?;

        Ok(data)
    }

    /// Write a framed message (length-prefixed with ULEB128)
    async fn write_frame(&mut self, data: &[u8]) -> Result<()> {
        if data.len() > MAX_MESSAGE_SIZE {
            bail!("Message too large: {} bytes (max {})", data.len(), MAX_MESSAGE_SIZE);
        }

        // Write length prefix
        let mut length_buf = Vec::new();
        write_uleb128(&mut length_buf, data.len() as u64)?;
        self.stream.write_all(&length_buf).await
            .context("Failed to write message length")?;

        // Write message data
        self.stream.write_all(data).await
            .context("Failed to write message data")?;

        // Flush to ensure data is sent immediately
        self.stream.flush().await
            .context("Failed to flush stream")?;

        Ok(())
    }

    /// Read a ULEB128-encoded u64 from the async stream
    async fn read_uleb128_async(&mut self) -> Result<u64> {
        let mut result = 0u64;
        let mut shift = 0;

        loop {
            if shift >= 64 {
                bail!("ULEB128 value too large");
            }

            let byte = self.stream.read_u8().await
                .context("Failed to read ULEB128 byte")?;

            result |= ((byte & 0x7F) as u64) << shift;

            if byte & 0x80 == 0 {
                break;
            }

            shift += 7;
        }

        Ok(result)
    }

    /// Split the connection into read and write halves
    pub fn into_split(self) -> (ConnectionReader, ConnectionWriter) {
        let (read_half, write_half) = self.stream.into_split();
        (
            ConnectionReader { reader: read_half },
            ConnectionWriter { writer: write_half },
        )
    }
}

/// Read half of a connection
pub struct ConnectionReader {
    reader: tokio::net::tcp::OwnedReadHalf,
}

impl ConnectionReader {
    pub async fn read_c2s(&mut self) -> Result<C2SMessage> {
        let data = self.read_frame().await?;
        let mut cursor = Cursor::new(data);
        C2SMessage::decode(&mut cursor)
            .context("Failed to decode C2S message")
    }

    async fn read_frame(&mut self) -> Result<Vec<u8>> {
        let length = self.read_uleb128_async().await
            .context("Failed to read message length")?;

        if length > MAX_MESSAGE_SIZE as u64 {
            bail!("Message too large: {} bytes", length);
        }

        let mut data = vec![0u8; length as usize];
        self.reader.read_exact(&mut data).await
            .context("Failed to read message data")?;

        Ok(data)
    }

    async fn read_uleb128_async(&mut self) -> Result<u64> {
        let mut result = 0u64;
        let mut shift = 0;

        loop {
            if shift >= 64 {
                bail!("ULEB128 value too large");
            }

            let byte = self.reader.read_u8().await
                .context("Failed to read ULEB128 byte")?;

            result |= ((byte & 0x7F) as u64) << shift;

            if byte & 0x80 == 0 {
                break;
            }

            shift += 7;
        }

        Ok(result)
    }
}

/// Write half of a connection
pub struct ConnectionWriter {
    writer: tokio::net::tcp::OwnedWriteHalf,
}

impl ConnectionWriter {
    pub async fn write_s2c(&mut self, msg: &S2CMessage) -> Result<()> {
        let mut data = Vec::new();
        msg.encode(&mut data)
            .context("Failed to encode S2C message")?;

        self.write_frame(&data).await
    }

    async fn write_frame(&mut self, data: &[u8]) -> Result<()> {
        if data.len() > MAX_MESSAGE_SIZE {
            bail!("Message too large: {} bytes", data.len());
        }

        let mut length_buf = Vec::new();
        write_uleb128(&mut length_buf, data.len() as u64)?;
        self.writer.write_all(&length_buf).await
            .context("Failed to write message length")?;

        self.writer.write_all(data).await
            .context("Failed to write message data")?;

        self.writer.flush().await
            .context("Failed to flush stream")?;

        Ok(())
    }
}
