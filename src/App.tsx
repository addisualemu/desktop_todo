import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./App.css";

interface Task {
  id?: number;
  title: string;
  description?: string;
  category: string;
  priority: string;
  due_date?: string;
  completed: boolean;
  created_at: string;
}

const CATEGORIES = ["Work", "Personal", "Shopping", "Health", "Other"];
const PRIORITIES = ["Low", "Medium", "High"];

function App() {
  const [tasks, setTasks] = useState<Task[]>([]);
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [category, setCategory] = useState("Personal");
  const [priority, setPriority] = useState("Medium");
  const [dueDate, setDueDate] = useState("");
  const [filter, setFilter] = useState<string>("all");
  const [sortBy, setSortBy] = useState<string>("date");

  useEffect(() => {
    loadTasks();
    saveWindowPosition();
  }, []);

  async function loadTasks() {
    try {
      const allTasks = await invoke<Task[]>("get_all_tasks");
      setTasks(allTasks);
    } catch (error) {
      console.error("Failed to load tasks:", error);
    }
  }

  async function saveWindowPosition() {
    const appWindow = getCurrentWindow();
    const position = await appWindow.outerPosition();
    
    setInterval(async () => {
      const pos = await appWindow.outerPosition();
      await invoke("save_window_position", { x: pos.x, y: pos.y });
    }, 5000);
  }

  async function addTask() {
    if (!title.trim()) return;

    const newTask: Task = {
      title,
      description: description || undefined,
      category,
      priority,
      due_date: dueDate || undefined,
      completed: false,
      created_at: new Date().toISOString(),
    };

    try {
      await invoke("create_task", { task: newTask });
      setTitle("");
      setDescription("");
      setDueDate("");
      await loadTasks();
    } catch (error) {
      console.error("Failed to create task:", error);
    }
  }

  async function toggleTask(task: Task) {
    const updatedTask = { ...task, completed: !task.completed };
    try {
      await invoke("update_task", { task: updatedTask });
      await loadTasks();
    } catch (error) {
      console.error("Failed to update task:", error);
    }
  }

  async function deleteTask(id: number) {
    try {
      await invoke("delete_task", { id });
      await loadTasks();
    } catch (error) {
      console.error("Failed to delete task:", error);
    }
  }

  function getFilteredAndSortedTasks() {
    let filtered = tasks;

    if (filter === "active") {
      filtered = tasks.filter(t => !t.completed);
    } else if (filter === "completed") {
      filtered = tasks.filter(t => t.completed);
    } else if (filter !== "all") {
      filtered = tasks.filter(t => t.category === filter);
    }

    if (sortBy === "priority") {
      const priorityOrder = { High: 0, Medium: 1, Low: 2 };
      filtered = [...filtered].sort((a, b) => 
        priorityOrder[a.priority as keyof typeof priorityOrder] - 
        priorityOrder[b.priority as keyof typeof priorityOrder]
      );
    } else if (sortBy === "dueDate") {
      filtered = [...filtered].sort((a, b) => {
        if (!a.due_date) return 1;
        if (!b.due_date) return -1;
        return new Date(a.due_date).getTime() - new Date(b.due_date).getTime();
      });
    }

    return filtered;
  }

  const getPriorityColor = (priority: string) => {
    switch (priority) {
      case "High": return "#ff4757";
      case "Medium": return "#ffa502";
      case "Low": return "#1e90ff";
      default: return "#888";
    }
  };

  return (
    <div className="app" data-tauri-drag-region>
      <div className="title-bar" data-tauri-drag-region>
        <h1 data-tauri-drag-region>✓ Floating Todo</h1>
      </div>

      <div className="input-section">
        <input
          type="text"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          onKeyPress={(e) => e.key === "Enter" && addTask()}
          placeholder="Add new task..."
          className="task-input"
        />
        
        <div className="task-options">
          <select value={category} onChange={(e) => setCategory(e.target.value)}>
            {CATEGORIES.map(cat => (
              <option key={cat} value={cat}>{cat}</option>
            ))}
          </select>
          
          <select value={priority} onChange={(e) => setPriority(e.target.value)}>
            {PRIORITIES.map(pri => (
              <option key={pri} value={pri}>{pri}</option>
            ))}
          </select>
          
          <input
            type="date"
            value={dueDate}
            onChange={(e) => setDueDate(e.target.value)}
            className="date-input"
          />
        </div>

        <button onClick={addTask} className="add-button">Add Task</button>
      </div>

      <div className="filters">
        <select value={filter} onChange={(e) => setFilter(e.target.value)} className="filter-select">
          <option value="all">All Tasks</option>
          <option value="active">Active</option>
          <option value="completed">Completed</option>
          {CATEGORIES.map(cat => (
            <option key={cat} value={cat}>{cat}</option>
          ))}
        </select>
        
        <select value={sortBy} onChange={(e) => setSortBy(e.target.value)} className="filter-select">
          <option value="date">Sort by Date</option>
          <option value="priority">Sort by Priority</option>
          <option value="dueDate">Sort by Due Date</option>
        </select>
      </div>

      <div className="task-list">
        {getFilteredAndSortedTasks().map((task) => (
          <div key={task.id} className={`task-item ${task.completed ? "completed" : ""}`}>
            <div className="task-content">
              <input
                type="checkbox"
                checked={task.completed}
                onChange={() => toggleTask(task)}
                className="task-checkbox"
              />
              <div className="task-details">
                <div className="task-title">{task.title}</div>
                <div className="task-meta">
                  <span className="task-category">{task.category}</span>
                  <span 
                    className="task-priority" 
                    style={{ color: getPriorityColor(task.priority) }}
                  >
                    {task.priority}
                  </span>
                  {task.due_date && (
                    <span className="task-due">
                      📅 {new Date(task.due_date).toLocaleDateString()}
                    </span>
                  )}
                </div>
              </div>
            </div>
            <button
              onClick={() => task.id && deleteTask(task.id)}
              className="delete-button"
            >
              ×
            </button>
          </div>
        ))}
        
        {getFilteredAndSortedTasks().length === 0 && (
          <div className="empty-state">No tasks found</div>
        )}
      </div>

      <div className="stats">
        {tasks.filter(t => !t.completed).length} active · {tasks.filter(t => t.completed).length} completed
      </div>
    </div>
  );
}

export default App;
