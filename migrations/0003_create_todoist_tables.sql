-- Cached Todoist Projects and active Tasks. External IDs keep their original strings and
-- have no foreign keys between caches, because each resource is retrieved independently.
-- A CHECK passes when its expression is NULL, so every combination check below tests NULL
-- explicitly and never evaluates to NULL.

CREATE TABLE todoist_projects (
    connection_id UUID NOT NULL REFERENCES connections (connection_id) ON DELETE CASCADE,
    project_id TEXT NOT NULL CONSTRAINT todoist_projects_project_id_check CHECK (project_id <> ''),
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    color TEXT NOT NULL,
    parent_id TEXT CONSTRAINT todoist_projects_parent_id_check CHECK (parent_id <> ''),
    workspace_id TEXT CONSTRAINT todoist_projects_workspace_id_check CHECK (workspace_id <> ''),
    folder_id TEXT CONSTRAINT todoist_projects_folder_id_check CHECK (folder_id <> ''),
    child_order INTEGER NOT NULL,
    default_order INTEGER NOT NULL,
    order_key TEXT,
    default_order_key TEXT,
    is_collapsed BOOLEAN NOT NULL,
    is_favorite BOOLEAN NOT NULL,
    is_shared BOOLEAN NOT NULL,
    is_inbox BOOLEAN NOT NULL,
    is_frozen BOOLEAN NOT NULL,
    view_style TEXT NOT NULL,
    created_at TIMESTAMPTZ(6),
    updated_at TIMESTAMPTZ(6),
    PRIMARY KEY (connection_id, project_id)
);

CREATE TABLE todoist_tasks (
    connection_id UUID NOT NULL REFERENCES connections (connection_id) ON DELETE CASCADE,
    task_id TEXT NOT NULL CONSTRAINT todoist_tasks_task_id_check CHECK (task_id <> ''),
    content TEXT NOT NULL,
    description TEXT NOT NULL,
    priority SMALLINT NOT NULL CONSTRAINT todoist_tasks_priority_check CHECK (priority BETWEEN 1 AND 4),
    -- array_position finds the first NULL element; an array without one passes, the empty
    -- array included.
    labels TEXT[] NOT NULL CONSTRAINT todoist_tasks_labels_check CHECK (array_position(labels, NULL) IS NULL),
    project_id TEXT NOT NULL CONSTRAINT todoist_tasks_project_id_check CHECK (project_id <> ''),
    section_id TEXT CONSTRAINT todoist_tasks_section_id_check CHECK (section_id <> ''),
    parent_id TEXT CONSTRAINT todoist_tasks_parent_id_check CHECK (parent_id <> ''),
    child_order INTEGER NOT NULL,
    day_order INTEGER NOT NULL,
    order_key TEXT,
    is_collapsed BOOLEAN NOT NULL,
    user_id TEXT NOT NULL CONSTRAINT todoist_tasks_user_id_check CHECK (user_id <> ''),
    added_by_uid TEXT CONSTRAINT todoist_tasks_added_by_uid_check CHECK (added_by_uid <> ''),
    assigned_by_uid TEXT CONSTRAINT todoist_tasks_assigned_by_uid_check CHECK (assigned_by_uid <> ''),
    responsible_uid TEXT CONSTRAINT todoist_tasks_responsible_uid_check CHECK (responsible_uid <> ''),
    added_at TIMESTAMPTZ(6),
    updated_at TIMESTAMPTZ(6),
    due_kind TEXT,
    due_date DATE,
    due_local_datetime TIMESTAMP(6),
    due_datetime TIMESTAMPTZ(6),
    due_timezone TEXT,
    due_is_recurring BOOLEAN,
    due_string TEXT,
    due_lang TEXT,
    deadline_date DATE,
    deadline_lang TEXT,
    duration_amount INTEGER,
    duration_unit TEXT,
    PRIMARY KEY (connection_id, task_id),
    -- No due date: all eight due columns are NULL. Otherwise the kind selects exactly one
    -- date column, recurrence and string are required, and due_lang may be NULL.
    CONSTRAINT todoist_tasks_due_check CHECK (
        (
            due_kind IS NULL
            AND due_date IS NULL
            AND due_local_datetime IS NULL
            AND due_datetime IS NULL
            AND due_timezone IS NULL
            AND due_is_recurring IS NULL
            AND due_string IS NULL
            AND due_lang IS NULL
        )
        OR (
            due_kind IS NOT NULL
            AND due_is_recurring IS NOT NULL
            AND due_string IS NOT NULL
            AND (
                (
                    due_kind = 'date'
                    AND due_date IS NOT NULL
                    AND due_local_datetime IS NULL
                    AND due_datetime IS NULL
                    AND due_timezone IS NULL
                )
                OR (
                    due_kind = 'floating'
                    AND due_local_datetime IS NOT NULL
                    AND due_date IS NULL
                    AND due_datetime IS NULL
                    AND due_timezone IS NULL
                )
                OR (
                    due_kind = 'fixed'
                    AND due_datetime IS NOT NULL
                    AND due_timezone IS NOT NULL
                    AND due_timezone <> ''
                    AND due_date IS NULL
                    AND due_local_datetime IS NULL
                )
            )
        )
    ),
    CONSTRAINT todoist_tasks_deadline_check CHECK (
        deadline_date IS NOT NULL OR deadline_lang IS NULL
    ),
    CONSTRAINT todoist_tasks_duration_check CHECK (
        (duration_amount IS NULL AND duration_unit IS NULL)
        OR (
            duration_amount IS NOT NULL
            AND duration_unit IS NOT NULL
            AND duration_amount > 0
            AND duration_unit IN ('minute', 'day')
        )
    )
);
