use std::sync::Arc;

use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{Task, TaskDto, TaskInput, TaskListDto};
use crate::repo;
use crate::services::skills::SkillService;

const MAX_NAME_CHARS: usize = 120;
const MAX_DESCRIPTION_CHARS: usize = 500;
const MAX_INSTRUCTIONS_CHARS: usize = 20_000;

pub struct TaskService {
    pool: SqlitePool,
    skills: Arc<SkillService>,
}

impl TaskService {
    pub fn new(pool: SqlitePool, skills: Arc<SkillService>) -> Arc<Self> {
        Arc::new(Self { pool, skills })
    }

    pub async fn list(&self) -> AppResult<TaskListDto> {
        let tasks = repo::list_tasks(&self.pool).await?;
        Ok(TaskListDto {
            items: tasks.iter().map(TaskDto::from).collect(),
        })
    }

    pub async fn create(&self, input: TaskInput) -> AppResult<TaskDto> {
        let (name, description, instructions, skills) = self.validate(input)?;
        let now = repo::now();
        let task = Task {
            id: Uuid::new_v4().to_string(),
            name,
            description,
            instructions,
            skills: serde_json::to_string(&skills)
                .map_err(|error| AppError::internal(error.to_string()))?,
            created_at: now.clone(),
            updated_at: now,
        };
        repo::insert_task(&self.pool, &task).await?;
        Ok(TaskDto::from(&task))
    }

    pub async fn update(&self, id: &str, input: TaskInput) -> AppResult<TaskDto> {
        let existing = repo::get_task(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::not_found(format!("task {id} not found")))?;
        let (name, description, instructions, skills) = self.validate(input)?;
        let task = Task {
            id: existing.id,
            name,
            description,
            instructions,
            skills: serde_json::to_string(&skills)
                .map_err(|error| AppError::internal(error.to_string()))?,
            created_at: existing.created_at,
            updated_at: repo::now(),
        };
        if !repo::update_task(&self.pool, &task).await? {
            return Err(AppError::not_found(format!("task {id} not found")));
        }
        Ok(TaskDto::from(&task))
    }

    pub async fn delete(&self, id: &str) -> AppResult<()> {
        if repo::delete_task(&self.pool, id).await? {
            Ok(())
        } else {
            Err(AppError::not_found(format!("task {id} not found")))
        }
    }

    fn validate(&self, input: TaskInput) -> AppResult<(String, String, String, Vec<String>)> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::bad_request("task name must not be empty"));
        }
        if name.chars().count() > MAX_NAME_CHARS {
            return Err(AppError::bad_request(format!(
                "task name must be at most {MAX_NAME_CHARS} characters"
            )));
        }
        let instructions = input.instructions.trim().to_string();
        if instructions.is_empty() {
            return Err(AppError::bad_request("task instructions must not be empty"));
        }
        if instructions.chars().count() > MAX_INSTRUCTIONS_CHARS {
            return Err(AppError::bad_request(format!(
                "task instructions must be at most {MAX_INSTRUCTIONS_CHARS} characters"
            )));
        }
        let description = input.description.unwrap_or_default().trim().to_string();
        if description.chars().count() > MAX_DESCRIPTION_CHARS {
            return Err(AppError::bad_request(format!(
                "task description must be at most {MAX_DESCRIPTION_CHARS} characters"
            )));
        }
        let skills = self.skills.validate_selection(input.skills)?;
        Ok((name, description, instructions, skills))
    }
}
