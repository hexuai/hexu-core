//! Async WebSocket transport for clients and already-upgraded server connections.
use futures_util::{SinkExt, StreamExt};
use rustls as _;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
pub use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream}; // Select the ring provider for tungstenite's TLS connector.

pub struct Socket<S>(pub WebSocketStream<S>);

/// Connect to ws:// or wss://. Callers supply any application handshake separately.
pub async fn connect(url: &str) -> Result<Socket<MaybeTlsStream<TcpStream>>, Error> {
    let (stream, _) = tokio_tungstenite::connect_async(url).await?;
    Ok(Socket(stream))
}

impl<S: AsyncRead + AsyncWrite + Unpin> Socket<S> {
    pub async fn send_json(&mut self, value: &impl serde::Serialize) -> Result<(), Error> {
        let text = serde_json::to_string(value)
            .map_err(|err| Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, err)))?;
        self.0.send(Message::text(text)).await
    }

    pub async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), Error> {
        self.0.send(Message::binary(bytes)).await
    }

    /// Preserve raw binary and handshake data. Flush automatic pong and close replies.
    pub async fn receive(&mut self) -> Result<Option<Message>, Error> {
        let frame = self.0.next().await.transpose()?;
        if matches!(frame, Some(Message::Ping(_) | Message::Close(_))) {
            self.0.flush().await?;
        }
        Ok(frame)
    }

    pub async fn close(&mut self) -> Result<(), Error> {
        self.0.close(None).await
    }
}
