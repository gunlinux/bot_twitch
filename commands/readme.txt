Commands now live in SQLite (/data/bot_twitch.db, `commands` table).

Markdown files here remain the import seed: `bot_twitch worker` (and
`bot_twitch import-commands`) upserts each `*.md` as `!<stem>`.
