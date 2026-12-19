-- Preserved from the Electron v1 schema; migration fixtures enforce compatibility.

    CREATE TABLE IF NOT EXISTS categories (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      color TEXT NOT NULL,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      updatedAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS todos (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      title TEXT NOT NULL,
      completed INTEGER DEFAULT 0,
      priority TEXT DEFAULT 'medium',
      dueDate TEXT,
      repeatType TEXT DEFAULT 'none',
      repeatInterval INTEGER,
      repeatDays TEXT,
      repeatLimit INTEGER,
      repeatCount INTEGER DEFAULT 0,
      repeatEndDate TEXT,
      categoryId TEXT,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      updatedAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      FOREIGN KEY (categoryId) REFERENCES categories(id) ON DELETE SET NULL
    );

    CREATE TABLE IF NOT EXISTS notes (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      title TEXT NOT NULL,
      content TEXT,
      folderId INTEGER,
      revision INTEGER DEFAULT 1,
      pinned INTEGER DEFAULT 0,
      important INTEGER DEFAULT 0,
      knowledgeStage TEXT DEFAULT 'captured',
      tags TEXT,
      lastViewedAt DATETIME,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      updatedAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );


    CREATE TABLE IF NOT EXISTS note_versions (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      noteId INTEGER NOT NULL,
      title TEXT NOT NULL,
      content TEXT,
      folderId INTEGER,
      revision INTEGER,
      savedAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      FOREIGN KEY (noteId) REFERENCES notes(id) ON DELETE CASCADE
    );

    CREATE TABLE IF NOT EXISTS schema_migrations (
      id TEXT PRIMARY KEY,
      appliedAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS note_links (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      sourceNoteId INTEGER NOT NULL,
      targetTitle TEXT NOT NULL,
      targetNormalized TEXT NOT NULL,
      targetNoteId INTEGER,
      raw TEXT,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      FOREIGN KEY (sourceNoteId) REFERENCES notes(id) ON DELETE CASCADE,
      FOREIGN KEY (targetNoteId) REFERENCES notes(id) ON DELETE SET NULL
    );

    CREATE TABLE IF NOT EXISTS note_mentions (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      sourceNoteId INTEGER NOT NULL,
      targetNoteId INTEGER NOT NULL,
      targetNormalized TEXT NOT NULL,
      count INTEGER DEFAULT 1,
      excerpt TEXT,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      FOREIGN KEY (sourceNoteId) REFERENCES notes(id) ON DELETE CASCADE,
      FOREIGN KEY (targetNoteId) REFERENCES notes(id) ON DELETE CASCADE
    );

    CREATE TABLE IF NOT EXISTS folders (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      name TEXT NOT NULL,
      color TEXT,
      parentId INTEGER,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );


    CREATE TABLE IF NOT EXISTS history (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      action TEXT,
      data TEXT,
      date TEXT,
      duration INTEGER,
      startTime TEXT,
      endTime TEXT,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );
    CREATE INDEX IF NOT EXISTS idx_history_action_date ON history(action, date);

    CREATE TABLE IF NOT EXISTS sessions (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      duration INTEGER,
      date TEXT,
      focusTime INTEGER,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS reminders (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      title TEXT NOT NULL,
      description TEXT,
      dueDate DATETIME,
      completed INTEGER DEFAULT 0,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS drawings (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      title TEXT NOT NULL,
      data TEXT NOT NULL,
      thumbnail TEXT,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      updatedAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS annotations (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      noteId TEXT NOT NULL UNIQUE,
      data TEXT NOT NULL,
      updatedAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS deadlines (
      id TEXT PRIMARY KEY,
      title TEXT NOT NULL,
      context TEXT,
      source TEXT NOT NULL DEFAULT 'manual',
      start TEXT,
      end TEXT NOT NULL,
      url TEXT,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      updatedAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS glossary_terms (
      id TEXT PRIMARY KEY,
      term TEXT NOT NULL COLLATE NOCASE UNIQUE,
      description TEXT,
      createdAt DATETIME DEFAULT CURRENT_TIMESTAMP,
      updatedAt DATETIME DEFAULT CURRENT_TIMESTAMP
    );

  CREATE TABLE IF NOT EXISTS workspaces (id TEXT PRIMARY KEY, name TEXT NOT NULL, kind TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', createdAt TEXT NOT NULL);
  CREATE TABLE IF NOT EXISTS workspace_notes (workspaceId TEXT REFERENCES workspaces(id) ON DELETE CASCADE, noteId INTEGER REFERENCES notes(id) ON DELETE CASCADE, PRIMARY KEY(workspaceId, noteId));
  CREATE TABLE IF NOT EXISTS workspace_deadlines (workspaceId TEXT REFERENCES workspaces(id) ON DELETE CASCADE, deadlineId TEXT REFERENCES deadlines(id) ON DELETE CASCADE, PRIMARY KEY(workspaceId, deadlineId));
  CREATE TABLE IF NOT EXISTS workspace_sessions (workspaceId TEXT REFERENCES workspaces(id) ON DELETE CASCADE, historyId INTEGER REFERENCES history(id) ON DELETE CASCADE, PRIMARY KEY(workspaceId, historyId));
  CREATE TABLE IF NOT EXISTS readings (id TEXT PRIMARY KEY, workspaceId TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE, title TEXT NOT NULL, url TEXT NOT NULL, completed INTEGER NOT NULL DEFAULT 0);
  CREATE TABLE IF NOT EXISTS study_steps (id TEXT PRIMARY KEY, workspaceId TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE, deadlineId TEXT REFERENCES deadlines(id) ON DELETE SET NULL, title TEXT NOT NULL, date TEXT NOT NULL, minutes INTEGER NOT NULL, completed INTEGER NOT NULL DEFAULT 0, targetEnd TEXT NOT NULL);
  CREATE TABLE IF NOT EXISTS flashcards (id TEXT PRIMARY KEY, workspaceId TEXT REFERENCES workspaces(id) ON DELETE SET NULL, noteId INTEGER REFERENCES notes(id) ON DELETE SET NULL, glossaryId TEXT REFERENCES glossary_terms(id) ON DELETE SET NULL, question TEXT NOT NULL, answer TEXT NOT NULL, dueAt TEXT NOT NULL, interval REAL NOT NULL DEFAULT 0, ease REAL NOT NULL DEFAULT 2.5, repetitions INTEGER NOT NULL DEFAULT 0, revision INTEGER NOT NULL DEFAULT 1, createdAt TEXT NOT NULL);
  CREATE TABLE IF NOT EXISTS card_reviews (id TEXT PRIMARY KEY, cardId TEXT NOT NULL REFERENCES flashcards(id) ON DELETE CASCADE, grade TEXT NOT NULL, reviewedAt TEXT NOT NULL);
  CREATE INDEX IF NOT EXISTS idx_cards_due ON flashcards(dueAt);
  CREATE INDEX IF NOT EXISTS idx_steps_date ON study_steps(date);
