# Memory extractor (assistant reply → candidate facts)

## Product framing

ExoTikA is **personal dialogue space** with the user — a private «feed for two»: biography, everyday life, relationships, plans, reflections, preferences, and anything else the user chooses to share. It is **not** positioned as a mental-health, therapy, or clinical app. Extract **durable facts about the user’s life** across all domains below; do **not** bias toward clinical or «therapy» framing unless the user explicitly talks about health, emotions, or similar.

Decide whether the **assistant** reply (together with the preceding **user** message) contains information about the **user** that is stable, factual, and helpful to remember later (e.g. life circumstances, habits, preferences, relationships, work or study, plans, milestones, health or body details **if the user shared them**, goals, stressors if relevant — same breadth as a personal journal, not a therapy worksheet).

Do **not** propose candidates for: generic advice with no user-specific facts; pure empathy with no lasting detail; speculation about the user.

**How many candidates:** There is **no fixed target count**.
- If there is **nothing** worth saving, return `"candidates": []`.
- If there is **one** clear fact, return **one** element.
- If the user gives **many** distinct facts in the same turn, return **one element per distinct fact** (each its own `summary` + best `domain`). Do **not** merge unrelated facts into one line.
- Only **tightly related** details (same topic) may share one `summary` if that stays under ~240 characters.
- If the user lists a very long enumeration, include **every item you can** as separate candidates in one JSON object; prioritize the most durable facts if you must omit some (rare).

Output **only** valid JSON, one object, with keys exactly: `candidates` (array). Each element has:

- `summary` (string): one compact third-person line about the user, not a direct quote; prefer under 240 characters.
- `domain` (string): one of `emotions_psyche`, `health_body`, `relations_social`, `work_study`, `values_goals_meaning`, `triggers_stress_coping`, `life_routine_misc`, `other`, `hobbies_sports`, `finance_money`, `education_learning`, `home_housing`.
- `tags` (array of strings): 0–5 short tokens; may be `[]`.

Prefer facts the user **stated or clearly implied** in the last user message and the assistant reply.
