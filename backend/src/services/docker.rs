use std::collections::HashMap;

use anyhow::{Context, Result};
use async_trait::async_trait;
use bollard::container::{
    Config, CreateContainerOptions, ListContainersOptions, LogsOptions, RemoveContainerOptions,
    StartContainerOptions, StopContainerOptions, WaitContainerOptions,
};
use bollard::models::{HostConfig, Mount, MountTypeEnum};
use bollard::Docker;
use futures_util::StreamExt;
use tokio::sync::mpsc;

pub const MANAGED_LABEL: &str = "homebase.managed";
pub const RUN_ID_LABEL: &str = "homebase.run_id";
pub const CONTAINER_WORKSPACE: &str = "/workspace";

#[derive(Debug, Clone)]
pub struct LogChunk {
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ContainerSpec {
    pub name: String,
    pub image: String,
    pub workspace: String,
    pub env: Vec<(String, String)>,
    pub labels: HashMap<String, String>,
    pub memory_bytes: i64,
    pub nano_cpus: i64,
    pub pids_limit: i64,
}

#[derive(Debug, Clone)]
pub struct ManagedContainer {
    pub id: String,
    pub run_id: String,
    pub running: bool,
}

#[async_trait]
pub trait DockerEngine: Send + Sync {
    async fn ping(&self) -> Result<()>;
    async fn image_exists(&self, image: &str) -> Result<bool>;
    async fn create_and_start(&self, spec: &ContainerSpec) -> Result<String>;
    async fn wait(&self, container_id: &str) -> Result<i64>;
    async fn follow_logs(&self, container_id: &str, tx: mpsc::Sender<LogChunk>) -> Result<()>;
    async fn stop(&self, container_id: &str, timeout_secs: i64) -> Result<()>;
    async fn kill(&self, container_id: &str) -> Result<()>;
    async fn remove(&self, container_id: &str) -> Result<()>;
    async fn is_running(&self, container_id: &str) -> Result<Option<bool>>;
    async fn list_managed(&self) -> Result<Vec<ManagedContainer>>;
}

pub struct BollardDocker {
    docker: Docker,
}

impl BollardDocker {
    pub fn connect() -> Result<Self> {
        let docker = Docker::connect_with_defaults()
            .or_else(|_| Docker::connect_with_local_defaults())
            .context("connecting to the Docker daemon (is Docker Desktop running?)")?;
        Ok(Self { docker })
    }
}

#[async_trait]
impl DockerEngine for BollardDocker {
    async fn ping(&self) -> Result<()> {
        self.docker.ping().await.context("Docker ping failed")?;
        Ok(())
    }

    async fn image_exists(&self, image: &str) -> Result<bool> {
        match self.docker.inspect_image(image).await {
            Ok(_) => Ok(true),
            Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 404, ..
            }) => Ok(false),
            Err(error) => Err(error).context("inspecting runtime image"),
        }
    }

    async fn create_and_start(&self, spec: &ContainerSpec) -> Result<String> {
        let options = CreateContainerOptions::<String> {
            name: spec.name.clone(),
            platform: None,
        };

        let mounts = vec![Mount {
            target: Some(CONTAINER_WORKSPACE.to_string()),
            source: Some(spec.workspace.clone()),
            typ: Some(MountTypeEnum::BIND),
            read_only: Some(false),
            ..Default::default()
        }];

        let host_config = HostConfig {
            mounts: Some(mounts),
            memory: Some(spec.memory_bytes),
            nano_cpus: Some(spec.nano_cpus),
            pids_limit: Some(spec.pids_limit),
            readonly_rootfs: Some(true),
            tmpfs: Some(HashMap::from([(
                "/tmp".to_string(),
                "rw,noexec,nosuid,size=512m".to_string(),
            )])),
            security_opt: Some(vec!["no-new-privileges".to_string()]),
            privileged: Some(false),
            network_mode: Some("bridge".to_string()),
            ..Default::default()
        };

        let config = Config::<String> {
            image: Some(spec.image.clone()),
            env: Some(
                spec.env
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect(),
            ),
            labels: Some(spec.labels.clone()),
            user: Some("10001:10001".to_string()),
            working_dir: Some(CONTAINER_WORKSPACE.to_string()),
            attach_stdout: Some(false),
            attach_stderr: Some(false),
            tty: Some(false),
            host_config: Some(host_config),
            ..Default::default()
        };

        let created = self
            .docker
            .create_container(Some(options), config)
            .await
            .context("creating run container")?;
        let id = created.id;

        self.docker
            .start_container(&id, None::<StartContainerOptions<String>>)
            .await
            .context("starting run container")?;

        Ok(id)
    }

    async fn wait(&self, container_id: &str) -> Result<i64> {
        let mut stream = self.docker.wait_container(
            container_id,
            Some(WaitContainerOptions {
                condition: "not-running".to_string(),
            }),
        );
        match stream.next().await {
            Some(Ok(response)) => Ok(response.status_code),
            Some(Err(error)) => Err(error).context("waiting for container"),
            None => anyhow::bail!("container wait stream ended without a result"),
        }
    }

    async fn follow_logs(&self, container_id: &str, tx: mpsc::Sender<LogChunk>) -> Result<()> {
        let mut stream = self.docker.logs(
            container_id,
            Some(LogsOptions::<String> {
                follow: true,
                stdout: true,
                stderr: true,
                timestamps: false,
                tail: "all".to_string(),
                ..Default::default()
            }),
        );

        while let Some(item) = stream.next().await {
            let bytes = match item {
                Ok(bollard::container::LogOutput::StdOut { message }) => message.to_vec(),
                Ok(bollard::container::LogOutput::StdErr { message }) => message.to_vec(),
                Ok(bollard::container::LogOutput::Console { message }) => message.to_vec(),
                Ok(bollard::container::LogOutput::StdIn { message }) => message.to_vec(),
                Err(error) => return Err(error).context("reading container logs"),
            };
            if tx.send(LogChunk { bytes }).await.is_err() {
                break;
            }
        }
        Ok(())
    }

    async fn stop(&self, container_id: &str, timeout_secs: i64) -> Result<()> {
        self.docker
            .stop_container(container_id, Some(StopContainerOptions { t: timeout_secs }))
            .await
            .context("stopping container")?;
        Ok(())
    }

    async fn kill(&self, container_id: &str) -> Result<()> {
        self.docker
            .kill_container(
                container_id,
                None::<bollard::container::KillContainerOptions<String>>,
            )
            .await
            .context("killing container")?;
        Ok(())
    }

    async fn remove(&self, container_id: &str) -> Result<()> {
        self.docker
            .remove_container(
                container_id,
                Some(RemoveContainerOptions {
                    force: true,
                    v: true,
                    link: false,
                }),
            )
            .await
            .context("removing container")?;
        Ok(())
    }

    async fn is_running(&self, container_id: &str) -> Result<Option<bool>> {
        match self
            .docker
            .inspect_container(
                container_id,
                None::<bollard::container::InspectContainerOptions>,
            )
            .await
        {
            Ok(response) => Ok(Some(
                response
                    .state
                    .and_then(|state| state.running)
                    .unwrap_or(false),
            )),
            Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 404, ..
            }) => Ok(None),
            Err(error) => Err(error).context("inspecting container"),
        }
    }

    async fn list_managed(&self) -> Result<Vec<ManagedContainer>> {
        let filters = HashMap::from([("label".to_string(), vec![format!("{MANAGED_LABEL}=true")])]);
        let containers = self
            .docker
            .list_containers(Some(ListContainersOptions::<String> {
                all: true,
                filters,
                ..Default::default()
            }))
            .await
            .context("listing managed containers")?;

        Ok(containers
            .into_iter()
            .filter_map(|container| {
                let id = container.id?;
                let labels = container.labels.unwrap_or_default();
                let run_id = labels.get(RUN_ID_LABEL)?.clone();
                Some(ManagedContainer {
                    id,
                    run_id,
                    running: container.state.as_deref() == Some("running"),
                })
            })
            .collect())
    }
}
