use tauri::{Manager, State, AppHandle};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use serde::{Deserialize, Serialize};
use rusqlite::{Connection, params};
use std::sync::Mutex;
use std::path::PathBuf;
use chrono::{DateTime, Utc};

// Task structure
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Task {
    pub id: Option<i64>,
    pub title: String,
    pub description: Option<String>,
    pub category: String,
    pub priority: String, // "Low", "Medium", "High"
    pub due_date: Option<String>,
    pub completed: bool,
    pub created_at: String,
}

// Window position structure
#[derive(Debug, Serialize, Deserialize)]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
}

// Database state
pub struct DbState(Mutex<Connection>);

// Initialize database
fn init_db(app_handle: &AppHandle) -> Result<Connection, rusqlite::Error> {
    let app_dir = app_handle.path().app_data_dir().expect("Failed to get app data dir");
    std::fs::create_dir_all(&app_dir).expect("Failed to create app data directory");
    
    let db_path = app_dir.join("tasks.db");
    let conn = Connection::open(db_path)?;
    
    conn.execute(
        "CREATE TABLE IF NOT EXISTS tasks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            description TEXT,
            category TEXT NOT NULL,
            priority TEXT NOT NULL,
            due_date TEXT,
            completed INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        )",
        [],
    )?;
    
    conn.execute(
        "CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
        [],
    )?;
    
    Ok(conn)
}

// Tauri commands
#[tauri::command]
fn create_task(task: Task, state: State<DbState>) -> Result<i64, String> {
    let conn = state.0.lock().unwrap();
    
    conn.execute(
        "INSERT INTO tasks (title, description, category, priority, due_date, completed, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            task.title,
            task.description,
            task.category,
            task.priority,
            task.due_date,
            if task.completed { 1 } else { 0 },
            task.created_at,
        ],
    ).map_err(|e| e.to_string())?;
    
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
fn get_all_tasks(state: State<DbState>) -> Result<Vec<Task>, String> {
    let conn = state.0.lock().unwrap();
    
    let mut stmt = conn.prepare(
        "SELECT id, title, description, category, priority, due_date, completed, created_at 
         FROM tasks ORDER BY created_at DESC"
    ).map_err(|e| e.to_string())?;
    
    let tasks = stmt.query_map([], |row| {
        Ok(Task {
            id: Some(row.get(0)?),
            title: row.get(1)?,
            description: row.get(2)?,
            category: row.get(3)?,
            priority: row.get(4)?,
            due_date: row.get(5)?,
            completed: row.get::<_, i32>(6)? == 1,
            created_at: row.get(7)?,
        })
    }).map_err(|e| e.to_string())?
    .collect::<Result<Vec<_>, _>>()
    .map_err(|e| e.to_string())?;
    
    Ok(tasks)
}

#[tauri::command]
fn update_task(task: Task, state: State<DbState>) -> Result<(), String> {
    let conn = state.0.lock().unwrap();
    
    conn.execute(
        "UPDATE tasks SET title = ?1, description = ?2, category = ?3, priority = ?4, 
         due_date = ?5, completed = ?6 WHERE id = ?7",
        params![
            task.title,
            task.description,
            task.category,
            task.priority,
            task.due_date,
            if task.completed { 1 } else { 0 },
            task.id,
        ],
    ).map_err(|e| e.to_string())?;
    
    Ok(())
}

#[tauri::command]
fn delete_task(id: i64, state: State<DbState>) -> Result<(), String> {
    let conn = state.0.lock().unwrap();
    
    conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    
    Ok(())
}

#[tauri::command]
fn save_window_position(x: i32, y: i32, state: State<DbState>) -> Result<(), String> {
    let conn = state.0.lock().unwrap();
    
    conn.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES ('window_x', ?1)",
        params![x.to_string()],
    ).map_err(|e| e.to_string())?;
    
    conn.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES ('window_y', ?1)",
        params![y.to_string()],
    ).map_err(|e| e.to_string())?;
    
    Ok(())
}

#[tauri::command]
fn get_window_position(state: State<DbState>) -> Result<Option<WindowPosition>, String> {
    let conn = state.0.lock().unwrap();
    
    let x: Result<String, _> = conn.query_row(
        "SELECT value FROM settings WHERE key = 'window_x'",
        [],
        |row| row.get(0),
    );
    
    let y: Result<String, _> = conn.query_row(
        "SELECT value FROM settings WHERE key = 'window_y'",
        [],
        |row| row.get(0),
    );
    
    match (x, y) {
        (Ok(x_str), Ok(y_str)) => {
            Ok(Some(WindowPosition {
                x: x_str.parse().unwrap_or(100),
                y: y_str.parse().unwrap_or(100),
            }))
        }
        _ => Ok(None),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .setup(|app| {
            // Initialize database
            let conn = init_db(&app.handle())?;
            app.manage(DbState(Mutex::new(conn)));
            
            // Restore window position
            let window = app.get_webview_window("main").unwrap();
            if let Ok(db_state) = app.try_state::<DbState>() {
                if let Ok(Some(pos)) = get_window_position(db_state.clone()) {
                    let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
                        x: pos.x,
                        y: pos.y,
                    }));
                }
            }
            
            // System tray setup
            let show_i = MenuItemBuilder::with_id("show", "Show").build(app)?;
            let hide_i = MenuItemBuilder::with_id("hide", "Hide").build(app)?;
            let quit_i = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
            let menu = MenuBuilder::new(app)
                .items(&[&show_i, &hide_i, &quit_i])
                .build()?;
            
            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .icon(app.default_window_icon().unwrap().clone())
                .on_menu_event(move |app, event| {
                    match event.id().as_ref() {
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                        "hide" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.hide();
                            }
                        }
                        "quit" => {
                            std::process::exit(0);
                        }
                        _ => {}
                    }
                })
                .build(app)?;
            
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            create_task,
            get_all_tasks,
            update_task,
            delete_task,
            save_window_position,
            get_window_position,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
