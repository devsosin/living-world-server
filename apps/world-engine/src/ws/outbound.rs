//! 연결당 보내기 대기열: 쓰기 태스크 하나가 대기열을 비우며 소켓에 쓴다.
//! 대기열이 차거나 쓰기가 늦으면 느린 구독자로 보고 끊는다 (클라이언트가 `resume_from` 으로 다시 붙는다).

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use futures_util::SinkExt;
use futures_util::stream::SplitSink;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{self, Sender};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::constants::{CLOSE_GRACE, OUTBOUND_CAPACITY, SEND_TIMEOUT};

/// 보내기 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queued {
    Ok,
    /// 대기열이 가득 찼다 (느린 구독자).
    Full,
    /// 쓰기 태스크가 이미 끝났다 (소켓이 끊겼다).
    Closed,
}

/// 쓰기 태스크의 손잡이.
#[derive(Debug)]
pub struct Outbound {
    queue: Sender<Message>,
    writer: JoinHandle<()>,
}

impl Outbound {
    /// 쓰기 태스크를 띄운다.
    pub fn spawn(mut sink: SplitSink<WebSocket, Message>) -> Outbound {
        let (queue, mut inbox) = mpsc::channel::<Message>(OUTBOUND_CAPACITY);
        let writer = tokio::spawn(async move {
            while let Some(message) = inbox.recv().await {
                let is_close = matches!(message, Message::Close(_));
                match timeout(SEND_TIMEOUT, sink.send(message)).await {
                    Ok(Ok(())) if !is_close => {}
                    _ => break,
                }
            }
            let _ = sink.close().await;
        });
        Outbound { queue, writer }
    }

    /// 기다리지 않고 대기열에 넣는다 (실시간 이벤트용).
    pub fn push(&self, message: Message) -> Queued {
        match self.queue.try_send(message) {
            Ok(()) => Queued::Ok,
            Err(TrySendError::Full(_)) => Queued::Full,
            Err(TrySendError::Closed(_)) => Queued::Closed,
        }
    }

    /// 자리가 날 때까지 기다려 넣는다 (시작 묶음용). 쓰기 태스크가 끝났으면 `false`.
    pub async fn push_wait(&self, message: Message) -> bool {
        self.queue.send(message).await.is_ok()
    }

    /// close 프레임을 보내고 쓰기 태스크가 끝나길 잠깐 기다린다. 대기열이 가득 차 close 를 못 넣으면
    /// 쓰기 태스크를 끊는다.
    pub async fn close(self, code: u16, reason: &'static str) {
        let frame = Message::Close(Some(CloseFrame {
            code,
            reason: reason.into(),
        }));
        let Outbound { queue, mut writer } = self;
        if queue.try_send(frame).is_err() {
            writer.abort();
            return;
        }
        drop(queue);
        if timeout(CLOSE_GRACE, &mut writer).await.is_err() {
            writer.abort();
        }
    }
}
