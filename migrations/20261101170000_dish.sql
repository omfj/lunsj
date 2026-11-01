-- The canteen menu, synced from Izy.
CREATE TABLE dish (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    izy_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    place TEXT,
    position INTEGER NOT NULL,
    date TEXT NOT NULL
);

CREATE INDEX dish_date_idx ON dish (date);
