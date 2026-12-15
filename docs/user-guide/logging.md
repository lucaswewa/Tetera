# Logging

The Logging tab shows the server's log: what Tetera did, and what went wrong, record by record as it happens. Use it to see why something failed, or to watch what the server does while you work in another window. It lists the records the server holds in memory, follows new ones as they come, and offers the log's files, when the server keeps them, to download.

## Its parts

- **The filters:** **Level**, **Target** and **Text**.
- **The counts:** how many records are listed, at each level.
- **The records:** a row each, the oldest at the top and the newest at the foot: its time, level, target and message.
- **A record's fields,** beside the list, when you choose one.
- **Log files,** under the list.

## Read the log

1. Open the tab. The records come, and the list goes to its end.
2. While the list is at its end, each new record is added at the foot and kept in view.
3. Scroll up to read, and the list holds where it is. Under it, *3 new records*, say, counts those that have come since. Press **Follow** to go back to the end and follow again.

For example, change the log filter in [Settings, System](settings.md#system) and come back: *the settings changed* is at the foot.

## Filter it

- **Level:** the least level listed. *Every level* lists all; *Warning* lists warnings, errors and critical records.
- **Target:** a module, such as `tetera_api`, and those inside it.
- **Text:** words in the message or a field, whatever their case.

The log is read again a moment after you stop typing, and new records are kept only if they match. When none match, it says *No record is listed: none the filters ask for.*

What the server records at all is its **Log filter**, in [Settings, System](settings.md#system). The Level here only narrows what is listed.

## A record's fields

1. Press a record. It is marked, and *Record …* shows beside the list: its time, level, target and message, and each of its fields.
2. Press **Close** to put it away.

## Log files

Under **Log files**, each of the server's files is listed with its size and when it was written. Press one to download it: its lines are JSON.

The server keeps files only when its configuration's `[log] file` is set. `configs/tetera.toml`, which `cargo xtask app` runs, has it as a comment until you uncomment it. Without it, the tab says *The server keeps no files: the configuration's [log] file isn't set.*

## What it says

| It says | What it means |
|---|---|
| *Reading the log.* | The records are being read. |
| *The log can't be read: …* | The server didn't answer; it says why. The list is read again once the server is back. |
| *No new record* | The list holds, and nothing has come since. |
| *No record is listed: none the filters ask for.* | Loosen the filters. |

See also: [Settings](settings.md#system) · [About](about.md) · [The guide](README.md) · [The keys](keys.md)
