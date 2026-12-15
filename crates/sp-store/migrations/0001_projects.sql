-- Projects: the apps ScreenPilot is allowed to test.
CREATE TABLE projects (
    id            TEXT    NOT NULL PRIMARY KEY, -- UUIDv7, sorts by creation time
    name          TEXT    NOT NULL,
    base_url      TEXT    NOT NULL,
    created_at_ms INTEGER NOT NULL              -- milliseconds since the Unix epoch
) STRICT;
