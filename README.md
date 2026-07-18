# applyr

A small CLI tool to scrape job offers, mainly because I wanted to play around with async Rust

Supports:
- [justjoin.it](https://justjoin.it).

## Usage

```
applyr <COMMAND>
```

### Commands

| Command | Description |
|---------|-------------|
| `add` | Add a new job application from a URL |
| `apply` | Mark an application as applied |
| `reject` | Mark an application as rejected |
| `archive` | Archive an application |
| `show` | Show details of an application |
| `list` | List all applications, optionally filtered by status |
| `init` | Create the default config file |


## Configuration

Run `applyr init` to create the default config at `~/.config/applyr.json`. You can set:

- `db_path`: custom path for the SQLite database
- `obscura_binary`: path to the [Obscura](https://github.com/nicediscover/obscura) browser binary (used for headless scraping)
