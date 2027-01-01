#![cfg(feature = "network")]
use futures_util::SinkExt;
use hexu_core::network::{Message, Socket, connect};
use tokio::{
    net::TcpListener,
    time::{Duration, timeout},
};

#[tokio::test]
async fn loopback_session_ping_binary_and_close() {
    timeout(Duration::from_secs(5), async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/ws", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut socket = Socket(tokio_tungstenite::accept_async(tcp).await.unwrap());
            let text = socket
                .receive()
                .await
                .unwrap()
                .unwrap()
                .into_text()
                .unwrap();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&text).unwrap(),
                serde_json::json!({"requestId":"req"})
            );
            socket.0.send(Message::Ping(vec![7].into())).await.unwrap();
            assert_eq!(
                socket.receive().await.unwrap(),
                Some(Message::Pong(vec![7].into()))
            );
            socket.send_binary(vec![0, 255, 2]).await.unwrap();
            socket.close().await.unwrap();
        });
        let mut client = connect(&url).await.unwrap();
        client
            .send_json(&serde_json::json!({"requestId":"req"}))
            .await
            .unwrap();
        assert!(matches!(
            client.receive().await.unwrap(),
            Some(Message::Ping(_))
        ));
        assert_eq!(
            client.receive().await.unwrap(),
            Some(Message::binary(vec![0, 255, 2]))
        );
        assert!(matches!(
            client.receive().await.unwrap(),
            Some(Message::Close(_))
        ));
        server.await.unwrap();
    })
    .await
    .unwrap();
}
