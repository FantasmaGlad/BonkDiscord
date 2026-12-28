-- SPDX-License-Identifier: MIT
-- SPDX-FileCopyrightText: 2026 FantasmaGlad

INSERT INTO totals SELECT command, SUM(runs) FROM usage WHERE true GROUP BY command
    ON CONFLICT DO UPDATE SET runs = MAX(runs, excluded.runs);
INSERT OR IGNORE INTO marks SELECT 'counting', MIN(hour) * 60 FROM usage HAVING COUNT(*) > 0;
INSERT OR IGNORE INTO told SELECT DISTINCT member, (SELECT COALESCE(MAX(sequence), 0) FROM publications) FROM follows;
INSERT INTO numbers SELECT 'subscription', MAX(id) FROM subscriptions WHERE true HAVING COUNT(*) > 0
    ON CONFLICT DO UPDATE SET last = MAX(last, excluded.last);
