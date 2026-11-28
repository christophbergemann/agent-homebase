use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::Result;
use async_trait::async_trait;
use tokio::sync::mpsc;

use super::docker::{ContainerSpec, DockerEngine, LogChunk, ManagedContainer};

#[derive(Default)]
pub struct FakeDocker {
    pub images: Mutex<HashSet<String>>,
    pub specs: Mutex<Vec<ContainerSpec>>,
    pub running: Mutex<HashSet<String>>,
    pub removed: Mutex<Vec<String>>,
    pub managed: Mutex<Vec<ManagedContainer>>,
    pub exit_code: Mutex<i64>,
    pub wait_delay: Mutex<Duration>,
    pub write_response: Mutex<bool>,
    pub counter: Mutex<usize>,
}

impl FakeDocker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_image(&self, image: &str) {
        self.images.lock().unwrap().insert(image.to_string());
    }

    pub fn set_wait_delay(&self, delay: Duration) {
        *self.wait_delay.lock().unwrap() = delay;
    }

    pub fn set_exit_code(&self, code: i64) {
        *self.exit_code.lock().unwrap() = code;
    }

    pub fn set_write_response(&self, enabled: bool) {
        *self.write_response.lock().unwrap() = enabled;
    }
}

#[async_trait]
impl DockerEngine for FakeDocker {
    async fn ping(&self) -> Result<()> {
        Ok(())
    }

    async fn image_exists(&self, image: &str) -> Result<bool> {
        Ok(self.images.lock().unwrap().contains(image))
    }

    async fn create_and_start(&self, spec: &ContainerSpec) -> Result<String> {
        let mut counter = self.counter.lock().unwrap();
        *counter += 1;
        let id = format!("fake-container-{counter}");
        drop(counter);

        self.specs.lock().unwrap().push(spec.clone());
        self.running.lock().unwrap().insert(id.clone());

        if *self.write_response.lock().unwrap() {
            let output: PathBuf = PathBuf::from(&spec.workspace).join("output");
            fs::create_dir_all(&output)?;
            fs::write(output.join("response.md"), "fake response\n")?;
            fs::write(output.join("result.json"), r#"{"status":"succeeded"}"#)?;
        }

        Ok(id)
    }

    async fn wait(&self, container_id: &str) -> Result<i64> {
        let delay = *self.wait_delay.lock().unwrap();
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        self.running.lock().unwrap().remove(container_id);
        let code = *self.exit_code.lock().unwrap();
        Ok(code)
    }

    async fn follow_logs(&self, _container_id: &str, tx: mpsc::Sender<LogChunk>) -> Result<()> {
        let _ = tx
            .send(LogChunk {
                bytes: b"fake container log\n".to_vec(),
            })
            .await;
        Ok(())
    }

    async fn stop(&self, container_id: &str, _timeout_secs: i64) -> Result<()> {
        self.running.lock().unwrap().remove(container_id);
        Ok(())
    }

    async fn kill(&self, container_id: &str) -> Result<()> {
        self.running.lock().unwrap().remove(container_id);
        Ok(())
    }

    async fn remove(&self, container_id: &str) -> Result<()> {
        self.removed.lock().unwrap().push(container_id.to_string());
        self.running.lock().unwrap().remove(container_id);
        Ok(())
    }

    async fn is_running(&self, container_id: &str) -> Result<Option<bool>> {
        Ok(Some(self.running.lock().unwrap().contains(container_id)))
    }

    async fn list_managed(&self) -> Result<Vec<ManagedContainer>> {
        Ok(self.managed.lock().unwrap().clone())
    }
}
