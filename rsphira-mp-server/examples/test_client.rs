use tokio::net::TcpStream;
use anyhow::Result;
use rsphira_mp_common::connection::Connection;
use rsphira_mp_common::protocol::{C2SMessage, S2CMessage};

#[tokio::main]
async fn main() -> Result<()> {
    println!("Connecting to server...");

    let stream = TcpStream::connect("127.0.0.1:12345").await?;
    let mut conn = Connection::new(stream)?;

    println!("Connected! Sending Ping...");

    // Send Ping (client sends C2S)
    conn.write_c2s(&C2SMessage::Ping).await?;

    // Wait for Pong (client receives S2C)
    let response = conn.read_s2c().await?;
    println!("Received: {:?}", response);

    // Try authentication
    println!("\nSending Auth request...");
    conn.write_c2s(&C2SMessage::Auth {
        token: "test-token-123".to_string(),
    }).await?;

    let response = conn.read_s2c().await?;
    println!("Received: {:?}", response);

    println!("\nTest completed successfully!");

    Ok(())
}
