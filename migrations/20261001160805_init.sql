CREATE TABLE lunch (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    ole_magnus INTEGER CHECK (ole_magnus BETWEEN 1 AND 100),
    mathias INTEGER CHECK (mathias BETWEEN 1 AND 100),
    sander INTEGER CHECK (sander BETWEEN 1 AND 100),
    date TEXT NOT NULL
);

CREATE INDEX lunch_date_idx ON lunch (date);
