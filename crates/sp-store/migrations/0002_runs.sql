-- Runs: one scenario, executed once against one project.
CREATE TABLE runs (
    id             TEXT    NOT NULL PRIMARY KEY, -- UUIDv7, sorts by creation time
    project_id     TEXT    NOT NULL REFERENCES projects (id),
    -- Copies, so an old run stays readable after the project or scenario changes.
    base_url       TEXT    NOT NULL,
    scenario_json  TEXT    NOT NULL,
    status         TEXT    NOT NULL,             -- sp_core::RunStatus
    error          TEXT,                         -- set when status is 'error'
    started_at_ms  INTEGER NOT NULL,
    finished_at_ms INTEGER
) STRICT;

-- What the browser reported, in order.
CREATE TABLE run_events (
    run_id     TEXT    NOT NULL REFERENCES runs (id),
    seq        INTEGER NOT NULL,
    at_ms      INTEGER NOT NULL,
    event_json TEXT    NOT NULL,                 -- sp_core::RunEvent
    PRIMARY KEY (run_id, seq)
) STRICT, WITHOUT ROWID;

-- What the rules concluded from those events.
CREATE TABLE observations (
    run_id   TEXT    NOT NULL REFERENCES runs (id),
    position INTEGER NOT NULL,
    rule     TEXT    NOT NULL,                   -- sp_core::Rule
    message  TEXT    NOT NULL,
    step     INTEGER,                            -- counted from 0
    PRIMARY KEY (run_id, position)
) STRICT, WITHOUT ROWID;
