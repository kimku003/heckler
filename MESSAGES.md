# MESSAGES

Specification of the message bank and the content rules. Applies to every message added
by an agent or a human contributor.

## 1. File format

`src-tauri/resources/messages.json` is a JSON array:

```json
[
  {
    "id": "dev-001",
    "text": "You suck at programming.",
    "category": "dev",
    "intensity": 2,
    "lang": "en"
  }
]
```

| Field | Rules |
|---|---|
| `id` | Unique, `<category>-<NNN>`, never reused or renumbered |
| `text` | 1 to 140 characters, one sentence or two short ones, no emoji spam (max 1 emoji) |
| `category` | `dev` · `finance` · `motivation` · `wellness` |
| `intensity` | `1` gentle teasing · `2` spicy roast · `3` brutal but still funny |
| `lang` | BCP-47 short code (`en`, later `fr`) |

Loader behavior: invalid or duplicate entries are skipped and logged, never fatal.

## 2. Categories

- **dev**: bugs, git, code review, side projects, impostor syndrome, Stack Overflow.
- **finance**: get-rich-quick, crypto/stock regret, side hustles, subscriptions.
- **motivation**: toxic-positivity parodies, hustle culture, procrastination.
- **wellness**: water, posture, sleep, breaks (roasted, but encouraging the healthy action).

## 3. Content rules (binding)

Allowed:
- Self-deprecating humor, sarcasm, hyperbole, absurdity, tech and hustle-culture satire.
- Roasting skills, habits, procrastination, code quality, bad financial instincts.

Forbidden:
- Slurs, or jokes targeting race, ethnicity, religion, gender, sexuality, disability, nationality, age.
- Sexual content, graphic violence, real people or brands as targets.
- Anything that could read as a sincere wish of harm, or that mocks self-harm, suicide, eating
  disorders, addiction, or mental illness. Idioms like "die trying" are OK only as clear figures of speech.
- Financial or medical advice presented as real advice.
- Messages that insult the user's worth as a person (roast the *behavior*, not the human).

Tone test before adding a message: *"Would a friend say this and everybody laugh, including the target?"*
If not, rewrite or drop it.

Intensity guide:
- 1: "Your code compiled on the first try. Suspicious."
- 2: "That function is 300 lines long. Bold."
- 3: "Your side project has more README than code. Again."

## 4. Contribution workflow

1. Append entries at the end of the array, continuing the id sequence.
2. Keep the bank balanced: aim for >= 25% of messages in each category and a mix of intensities.
3. Run `cargo test` (a test validates schema, uniqueness, length and category values).
4. Update the count in `docs/PRD.md` §11 progress if relevant.

## 5. Custom (user) messages

Same schema, stored in the app data dir as `custom_messages.json`. ids are generated as
`custom-<uuid>`. The same length limits apply; content rules are the user's responsibility
but the app does not ship any message that violates this document.
