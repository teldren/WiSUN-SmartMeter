use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::mpsc,
    task::JoinHandle,
};
use tokio_serial::SerialPortBuilderExt;
use tracing::{error, warn};

use crate::error::SerialError;

#[derive(Debug, Clone)]
pub struct SerialCommand {
    pub body: Vec<u8>,
}

#[derive(Debug)]
pub enum SerialEvent {
    Line(String),
    IoError(String),
}

pub struct WisunClient {
    tx: Option<mpsc::Sender<SerialCommand>>,
    reader_task: Option<JoinHandle<()>>,
    writer_task: Option<JoinHandle<()>>,
}

impl WisunClient {
    pub async fn start(
        device: &str,
        baudrate: u32,
    ) -> Result<(Self, mpsc::Receiver<SerialEvent>), SerialError> {
        let port = tokio_serial::new(device, baudrate)
            .timeout(std::time::Duration::from_millis(200))
            .open_native_async()
            .map_err(|e| SerialError::Io(format!("failed to open serial: {e}")))?;

        let (reader_half, mut writer_half) = tokio::io::split(port);
        let mut reader = BufReader::new(reader_half);

        // For sending command channel
        let (cmd_tx, mut cmd_rx) = mpsc::channel::<SerialCommand>(256);
        // For receiving data channel
        let (event_tx, event_rx) = mpsc::channel::<SerialEvent>(1024);

        // Serial reader task
        let event_tx_reader = event_tx.clone();
        let reader_task = tokio::spawn(async move {
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line).await {
                    Ok(0) => {
                        warn!("serial reader reached EOF");
                        break;
                    }
                    Ok(_) => {
                        if event_tx_reader.send(SerialEvent::Line(line)).await.is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = event_tx_reader
                            .send(SerialEvent::IoError(format!("reader error: {e}")))
                            .await;
                        break;
                    }
                }
            }
        });

        // Command sender task
        let writer_task = tokio::spawn(async move {
            while let Some(cmd) = cmd_rx.recv().await {
                if let Err(e) = writer_half.write_all(&cmd.body).await {
                    let _ = event_tx
                        .send(SerialEvent::IoError(format!("writer error: {e}")))
                        .await;
                    error!(error = %e, "serial writer failed");
                    break;
                }
                if let Err(e) = writer_half.flush().await {
                    let _ = event_tx
                        .send(SerialEvent::IoError(format!("writer flush error: {e}")))
                        .await;
                    error!(error = %e, "serial writer flush failed");
                    break;
                }
            }
        });

        Ok((
            Self {
                tx: Some(cmd_tx),
                reader_task: Some(reader_task),
                writer_task: Some(writer_task),
            },
            event_rx,
        ))
    }

    pub async fn send(&self, cmd: SerialCommand) -> Result<(), SerialError> {
        let tx = self
            .tx
            .as_ref()
            .ok_or_else(|| SerialError::Io("client is already shutting down".into()))?;
        tx.send(cmd)
            .await
            .map_err(|e| SerialError::Io(format!("send queue failed: {e}")))
    }

    pub async fn shutdown(mut self) -> Result<(), SerialError> {
        self.tx.take();

        if let Some(mut writer_task) = self.writer_task.take() {
            let writer_done =
                tokio::time::timeout(std::time::Duration::from_millis(500), &mut writer_task).await;
            if writer_done.is_err() {
                writer_task.abort();
                let _ = writer_task.await;
            }
        }

        if let Some(mut reader_task) = self.reader_task.take() {
            let reader_done =
                tokio::time::timeout(std::time::Duration::from_millis(500), &mut reader_task).await;
            if reader_done.is_err() {
                reader_task.abort();
                let _ = reader_task.await;
            }
        }

        Ok(())
    }
}

impl Drop for WisunClient {
    fn drop(&mut self) {
        if let Some(reader_task) = self.reader_task.take() {
            reader_task.abort();
        }
        if let Some(writer_task) = self.writer_task.take() {
            writer_task.abort();
        }
    }
}
