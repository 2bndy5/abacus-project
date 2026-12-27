# Currency: design

For people who want to know roughly what a price is in their own money, without a calculator that goes online behind
their back. Issue [#45](https://github.com/2bndy5/abacus-project/issues/45).

"(call)" marks a choice made while writing this, not by the owner.

## Goals

- Currency is one more kind in the converter, beside length and weight.
- It works from saved rates. Without a network, saved rates still convert. Without both, there is no conversion.
- Abacus asks once before it goes online for the first time. After that it fetches at most once a day by itself, and
  only while currencies are shown (picked by the owner).
- The settings say how often it fetches, and from where.
- Every answer says from which day its rates are.

## Not now

- Currencies that the European Central Bank has no rate for, crypto, and metals.
- Rates of an earlier day, charts, and fees of banks.
- Own rates, and sources with a key.
- TLS without C, such as `rustls` with `graviola`. The owner wants to try that some other time.

## What must not happen

- A request before the user said yes, or while another kind or mode is shown.
- A request that tells what is calculated. Abacus always asks for the whole table.
- Old rates that look like those of today.
- Good rates that are replaced by a broken or shorter table.
- A window that waits for the network.

## Approaches

| Where the rates come from | Good | Bad |
|---|---|---|
| **The central bank itself on computers, Frankfurter on the web (picked by the owner)** | On a computer, nobody is in between | Two forms to read |
| Frankfurter everywhere | One form | One more party sees the address of every user |
| A copy beside the web page, made by our CI | Nobody else is asked | A job every day, and GitHub sees the address instead |

A page in a browser may not read the file of the central bank, since it does not send the header for that.
[Frankfurter](https://frankfurter.dev) passes the same rates on, and does. It needs no key and says that it keeps no log
of requests. Cloudflare is in front of it.

| How computers fetch | Good | Bad |
|---|---|---|
| **`ureq` with `rustls` and `aws-lc` (picked by the owner)** | Usual in Rust, and the same on all systems | Needs a C compiler to build |
| The TLS of the system | No C on Windows and macOS | OpenSSL on Linux |

Tried on Windows: both sources answer, and a small program with it has 3 MB. All licenses fit the GPL.

## The window

```
┌──────────────────────────────┐   ┌──────────────────────────────┐
│ ≡  Currency ⌄                │   │ ≡  Currency ⌄                │
│                          100 │   │ Abacus needs exchange rates  │
│ US dollar ⌄              [⇄] │   │ from the internet. It gets   │
│                       93.50… │   │ the whole list at most once  │
│ Euro ⌄                       │   │ a day, from ecb.europa.eu,   │
│ ECB, 24 Dec 2026         [↻] │   │ which sees your IP address   │
│ GBP 78.28…      JPY 16195…   │   │ but not what you calculate.  │
│ CHF 86.48…      SEK 1050.77… │   │ [ Get rates ]                │
│ [ keys ]                     │   │ [ Only when I press ↻ ]      │
└──────────────────────────────┘   └──────────────────────────────┘
```

- The question takes the place of the units, the answer and the list (call), since a low window has no room for both. The keys still work, and other kinds can be chosen. It
  names the source that is set. "Only when I press ↻" fetches nothing yet, and changes the setting.
- `↻` fetches now. While that runs, it is dimmed. With the setting "Never", it is not there.
- The menus show the names, such as "US dollar", and the list shows the codes, such as `USD`.
- The first pair is US dollar to euro (call).
- The small window that stays on top has no converter, so it shows no rates either.

| When | What it says |
|---|---|
| No rates, and allowed to fetch | "Getting exchange rates…", then the answer |
| No rates, and it failed | "No exchange rates yet. Is there a network?" with `↻` |
| No rates, and "Only when I press" | "No exchange rates yet" with `↻` |
| No rates, and "Never" | "No exchange rates. The settings do not allow to get them" |
| Rates are there, and fetching failed | The old rates and their day, and "Could not get newer ones" |
| Rates are more than 7 days old | The day is in the color of notes (call) |

## Fetching

- By itself only if all of this is true: the setting is "Daily", currencies are shown, this source did not succeed today, and it
  did not fail in the last hour (call). Today is the local date. A clock that was set back does not stop it for long: a
  time in the future counts as none.
- The central bank renews its rates on working days at about 16:00 in Frankfurt. So rates of Friday are normal on
  Sunday, and a fetch in the morning gets those of the day before. `↻` gets newer ones in the afternoon.
- `https` only. No redirects, no cookies, no referrer, and no name or version of the program where that can be left out.
- It gives up after 15 seconds, and takes 64 KB at most (call).
- It runs in a thread on computers, and with the browser's `fetch` on the web.
- When rates arrive, a line that is not finished is converted again, and so is one that waited for them. A finished
  answer stays as it is, with its day (call).
- An answer that comes after another source was chosen, or after "Never", is thrown away.

A table is only taken if

- it has a day that is not before that of the saved one from the same source, and not more than a day in the future,
- each rate is a positive decimal number of at most 20 characters, and
- it has the US dollar and at least 20 currencies (call).

Codes that Abacus does not know are skipped. A currency of ours that is missing has no value, as other units past the
limits. Everything else leaves the saved rates as they are, and counts as failed.

Without rates, `=` says why there is no answer, and nothing goes into the history.

## Settings

A part "Currency", with

- **Get exchange rates:** "Daily", "Only when I press" and "Never". Before the question was answered, none is chosen.
  Choosing "Daily" answers it.
- **Source:** on computers "European Central Bank" and "Frankfurter", each with its address below. Frankfurter has to be
  chosen there (owner), and says: "Passes on the rates of the European Central Bank. The web version always uses it. Its
  traffic goes through Cloudflare, which sees your IP address." On the web there is only Frankfurter, so it is shown as
  text with the same note.

Both should have the same rates, but one can be late or have a mistake. Then a computer and the web version give different
answers. So the line with the day always names the source: "ECB, 24 Dec 2026" or "ECB via Frankfurter, 24 Dec 2026".
Choosing Frankfurter on a computer makes both the same.

After another source was chosen, the saved rates stay until those of the new one are there. With "Daily", they are fetched
at once if currencies are shown, even if the other source was asked today. They are taken even if their day is earlier.

## Numbers

- Rates are kept as the decimals they were sent as, never as an `f64`. Both sources tell what one euro is in each
  currency. Between two others, it goes through the euro.
- `ans` gets the value of the line. Memory gets the converted one, with its exact value. Both are as for other units.
- An answer is rounded to 2 decimals, or 0 for the yen, the won and the króna. If it is below 1, it has 4 digits that
  count instead, since 1 rupiah would be 0.00 euros (call). Whole amounts that are exact have no decimals: "100". What was cut off shows as `…`, as everywhere.
- Copying copies the shown digits, without the `…`, as everywhere.
- Rates are only for information, as the central bank says itself. The settings say so below the source.

## Memory and files

- An entry of the history keeps its value and the day of its rates. Using its line again calculates with the rates of
  now.
- The rates are saved under a key of their own beside the session, with their day, their source, and the times of the
  last fetch and the last failure. If they cannot be read, there are none.
- File version 7, since an older Abacus does not know the kind. `saved-6.ron` is added.

## Parts

- `abacus-units`: the kind `Currency` with 30 units, and a table of rates that is given to a conversion. It has no
  network and no clock, and still builds for the Pico. Converting money without rates is an error of its own. A new kind
  breaks code that matches on all kinds, so this is a breaking change.
- `session/rates.rs`: reading both forms, checking a table, and deciding whether to fetch. All of it works without a
  network and with a given time, so that tests can cover it.
- `fetch.rs`: the only place with a network. One function for computers, one for the web. Tests put another one in its
  place, so that no test goes online.
- `ui/units.rs`: the line with the day and `↻`, and the question.
- The README and `AGENTS.md` say that building the app now needs a C compiler. The rule becomes: no C but `aws-lc`. The
  web version and the libraries still need none.

## Done when

1. With the rates of 24 Dec 2026, 100 US dollars are 93.50… euros, and 100 euros are exactly 106.95 US dollars.
2. A new Abacus sends nothing until the question is answered, also when currencies are opened. A test counts requests.
3. Leaving currencies open for a day makes at most one request that succeeds.
4. Without a network, saved rates convert and show their day.
5. A broken, empty, huge or older table changes nothing.
6. It works in the browser version and on a phone.
7. The release builds for Windows, Linux, macOS and the web pass.
