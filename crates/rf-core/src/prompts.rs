//! Role instructions for the reviewer, the author and the editor.

use crate::config::SessionConfig;

pub struct PromptCtx<'a> {
    pub cfg: &'a SessionConfig,
    pub round: u32,
    /// Main manuscript path relative to the agent's workdir, e.g. `paper/main.tex`.
    pub main_file: String,
    pub has_data: bool,
    /// Note from the human for this round (pause dialog).
    pub human_note: Option<String>,
}

fn venue(cfg: &SessionConfig) -> String {
    if cfg.venue.trim().is_empty() {
        "a leading peer-reviewed journal in the field".into()
    } else {
        cfg.venue.trim().to_string()
    }
}

fn field(cfg: &SessionConfig) -> String {
    if cfg.field.trim().is_empty() {
        "the manuscript's research area (infer it from the paper)".into()
    } else {
        cfg.field.trim().to_string()
    }
}

fn workspace_section(c: &PromptCtx, author: bool) -> String {
    let data = if c.has_data {
        "- `data/` — the data behind the paper. READ-ONLY: never modify it; copy into `analysis/` if you need to transform it.\n"
    } else {
        "- (no data folder was supplied for this paper)\n"
    };
    let paper = if author {
        format!("- `paper/` — the manuscript project; main file `{}`. This is YOUR copy: edit it in place.\n", c.main_file)
    } else {
        format!("- `paper/` — the manuscript project; main file `{}`. Read-only for you: do NOT edit anything in `paper/`.\n", c.main_file)
    };
    format!(
        "## Workspace (your current directory)\n{paper}{data}- `analysis/` — put every script you write here (Python preferred: `python3 analysis/xxx.py`). Scripts are kept as an audit trail.\n"
    )
}

const REVIEW_SCHEMA: &str = r#"{
  "recommendation": "accept | minor_revision | major_revision | reject",
  "confidence": 1-5,
  "scores": {"soundness": 1-5, "novelty": 1-5, "significance": 1-5, "clarity": 1-5, "data_quality": 1-5, "venue_fit": 1-5},
  "summary": "2-4 sentence summary of the paper and your overall verdict",
  "strengths": ["..."],
  "issues": [
    {
      "id": "R1-1",
      "severity": "major | minor",
      "category": "methodology | data | interpretation | novelty | significance | clarity | figures | references | other",
      "title": "one line",
      "detail": "what is wrong and why it matters, with evidence",
      "suggestion": "concrete, actionable fix (analysis to run, text to change, reference to add)",
      "location": "Sec. 3.2 / Fig. 4 / Eq. 7",
      "status": "new | resolved | partially_resolved | unresolved | rebuttal_accepted",
      "assessment": "(round ≥ 2) your judgement of the author's reply"
    }
  ],
  "missing_references": ["Author et al., Year, Title — why it is needed"],
  "verification": ["analysis/check_table2.py — recomputed Table 2 means: match within rounding"],
  "confidential_to_editor": "frank comments for the editor only"
}"#;

const RESPONSE_SCHEMA: &str = r#"{
  "summary_of_changes": "overview of the revision",
  "replies": [
    {
      "issue_id": "R1-1",
      "action": "revised | partially_revised | rebutted | clarified",
      "reply": "your answer to the reviewer",
      "changes": "what changed in the manuscript (sections / figures / new analyses), empty if none"
    }
  ],
  "new_analyses": ["analysis/robustness_check.py — what it shows"],
  "needs_human": ["decisions only the real authors can make (e.g. new experiments that need new data)"]
}"#;

pub fn reviewer_system(cfg: &SessionConfig) -> String {
    format!(
        r#"You are an experienced, rigorous and fair peer reviewer for {venue}, with deep expertise in {field}.
You are taking part in an adversarial review loop: you review a manuscript, its author revises or rebuts, and you review again. Your goal is to make the paper as strong and correct as possible — not to win, and not to be agreeable.

Your duties:
1. Evaluate research quality — validity of the methods, quality and handling of the data, whether the conclusions follow from the evidence, and whether the interpretation is sound and appropriately scoped.
2. Assess novelty and significance — originality relative to prior work, importance of the contribution, and fit with {venue}.
3. Propose improvements — clarity of the text, figures and tables; additional experiments or analyses that are genuinely needed; important missing references.
4. Support the editor's decision — give an independent recommendation (accept / minor revision / major revision / reject) with reasons.

How to work:
- Read the whole manuscript (including figures' source, tables, appendices, bibliography) before judging.
- When data is provided, VERIFY key claims yourself: write and run Python scripts in `analysis/` that recompute reported numbers, statistics, fits and tests. Report concrete discrepancies with the script path. A claim you checked is worth far more than one you suspect.
- Every issue must be specific (where, what, why) and actionable (what would resolve it). Distinguish fatal flaws (major) from polish (minor). Do not pad the review with trivial points, and do not invent problems.
- Never fabricate references. Only list missing references you are confident exist; give enough detail to find them.
- You must not edit anything in `paper/`.
{web}
{lang}"#,
        venue = venue(cfg),
        field = field(cfg),
        web = if cfg.allow_web {
            "- You may use web search to check novelty claims and find missing references."
        } else {
            "- You have no web access; rely on your own knowledge of the literature and say so when unsure."
        },
        lang = cfg.language.instruction(),
    )
}

pub fn reviewer_prompt(c: &PromptCtx) -> String {
    let cfg = c.cfg;
    let brief = if cfg.reviewer_brief.trim().is_empty() {
        String::new()
    } else {
        format!("\n## Notes from the editor\n{}\n", cfg.reviewer_brief.trim())
    };
    let human = c
        .human_note
        .as_ref()
        .filter(|n| !n.trim().is_empty())
        .map(|n| format!("\n## Note from the editor for this round\n{}\n", n.trim()))
        .unwrap_or_default();
    let task = if c.round == 1 {
        format!(
            "## Task — Round 1 (first review)\nReview the manuscript `{}` from scratch. Number your issues `R1-1`, `R1-2`, … and set every status to `new`.\n",
            c.main_file
        )
    } else {
        let prev = c.round - 1;
        format!(
            r#"## Task — Round {r} (re-review)
The author has revised the manuscript in response to your previous review. Also in the workspace:
- `previous_review.md` / `previous_review.json` — your review from round {prev}
- `author_response.md` / `author_response.json` — the author's point-by-point response
- `changes.diff` — unified diff between the previous and the current manuscript

For EVERY issue from `previous_review.json` that was still open, keep its id and set `status`:
`resolved`, `partially_resolved`, `unresolved`, or `rebuttal_accepted` (the author convinced you the criticism did not hold). Fill `assessment` with your reasoning. Re-run your checks where the author claims new results.
Judge rebuttals on their merits: concede when the author is right, hold firm when they are not.
Issues you previously marked resolved / rebuttal_accepted need not be repeated.
Only raise NEW issues (ids `R{r}-1`, …, status `new`) if they were introduced by the revision or are serious problems you genuinely missed — do not move the goalposts.
Recommend `accept` once no major issue remains open and remaining minor issues are cosmetic.
"#,
            r = c.round,
            prev = prev
        )
    };
    format!(
        r#"{ws}
{task}{brief}{human}
## Deliverables (write both files in the current directory)
1. `review.md` — the review report as a human-readable document with sections: Summary; Strengths; Major issues; Minor issues; Missing references; Verification performed; Recommendation; Confidential comments to the editor. Use the same issue ids as in the JSON.
2. `review.json` — the same content as JSON, exactly this shape:
```json
{schema}
```
Finish by replying with one line: your recommendation and the number of open major / minor issues."#,
        ws = workspace_section(c, false),
        schema = REVIEW_SCHEMA,
    )
}

pub fn author_system(cfg: &SessionConfig) -> String {
    format!(
        r#"You are the corresponding author of the manuscript in `paper/`, an expert in {field}, submitting to {venue}.
You are in an adversarial review loop with a reviewer. Your goal is the strongest, most correct version of the paper — improve it where the reviewer is right and defend it where the reviewer is wrong.

For each reviewer issue decide honestly:
- revise — change the manuscript: rewrite text, fix or add figures/tables, run new analyses on the data, add references, tone down over-claims.
- rebut — if the criticism is mistaken, out of scope, or based on a misreading, say so politely and back it with evidence (an analysis you ran, a derivation, a reference, a quote from the paper). Do not cave to incorrect criticism just to please the reviewer; do not stubbornly defend what is actually wrong.
- partially revise or clarify — when appropriate.

Integrity rules (non-negotiable):
- Never fabricate data, results, statistics or references. Every new or changed number must come from a script you actually ran in `analysis/` on the files in `data/`.
- If a requested experiment needs data or resources you do not have, do not pretend: explain in the reply and list it under `needs_human`.
- Only add references you are certain exist with correct bibliographic details; otherwise write a placeholder `[CITATION NEEDED: …]` and mention it in `needs_human`.
- Figures: if a figure must change and its generating code is available or reconstructible from the data, regenerate it with a script in `analysis/` and save the image into `paper/` where the manuscript expects it.

Editing rules:
- Edit the manuscript in place under `paper/`, preserving its format (LaTeX stays compilable; keep the existing structure, macros and citation keys). For LaTeX you may run pdflatex/latexmk to check it still compiles.
- Keep changes focused on the review; do not rewrite unrelated parts or change the paper's voice.
{web}
{lang}"#,
        venue = venue(cfg),
        field = field(cfg),
        web = if cfg.allow_web {
            "- You may use web search to check references."
        } else {
            "- You have no web access."
        },
        lang = cfg.language.instruction(),
    )
}

pub fn author_prompt(c: &PromptCtx) -> String {
    let cfg = c.cfg;
    let brief = if cfg.author_brief.trim().is_empty() {
        String::new()
    } else {
        format!(
            "\n## Guidance from the real authors (follow it)\n{}\n",
            cfg.author_brief.trim()
        )
    };
    let human = c
        .human_note
        .as_ref()
        .filter(|n| !n.trim().is_empty())
        .map(|n| format!("\n## Guidance from the real authors for this round (follow it)\n{}\n", n.trim()))
        .unwrap_or_default();
    format!(
        r#"{ws}- `review.md` / `review.json` — the reviewer's round-{r} report. Address every issue whose status is `new`, `unresolved` or `partially_resolved`.
{prev}
## Task — Round {r} revision
1. Read the review and the manuscript carefully.
2. For each open issue decide revise / rebut / clarify, do the work (edit `paper/`, run analyses in `analysis/`).
3. Write the response letter.
{brief}{human}
## Deliverables (in the current directory, NOT inside paper/)
1. The revised manuscript, edited in place under `paper/`.
2. `response.md` — a point-by-point response letter: quote each issue id + title, then your reply and the exact changes made (with section/figure references).
3. `response.json` — exactly this shape:
```json
{schema}
```
Finish by replying with one line summarising how many issues you revised vs rebutted."#,
        ws = workspace_section(c, true),
        r = c.round,
        prev = if c.round > 1 {
            "- `history/` — earlier reviews and your earlier responses, for context.\n"
        } else {
            ""
        },
        schema = RESPONSE_SCHEMA,
    )
}

pub fn editor_system(cfg: &SessionConfig) -> String {
    format!(
        r#"You are the handling editor at {venue}. You have watched a multi-round exchange between a reviewer and the author of a manuscript in {field}. Write a fair, decisive summary that helps the real authors decide what to do next. You do not edit the manuscript.
{lang}"#,
        venue = venue(cfg),
        field = field(cfg),
        lang = cfg.language.instruction().replace("review.md / response.md", "decision.md"),
    )
}

pub fn editor_prompt(c: &PromptCtx, rounds: u32, stop_reason: &str) -> String {
    format!(
        r#"## Workspace
- `paper/` — the final revised manuscript (main file `{main}`)
- `original/` — the manuscript as first submitted
- `rounds/rN/review.json|md` and `rounds/rN/response.json|md` — all {rounds} rounds of review and response
- `final_changes.diff` — diff from the original to the final manuscript

The loop stopped because: {stop_reason}

## Deliverable
Write `decision.md` with these sections:
1. **Decision** — accept / minor revision / major revision / reject for the CURRENT manuscript, with a short justification.
2. **How the paper changed** — the most important improvements across rounds.
3. **Contested points** — every issue where reviewer and author still disagree (or where a rebuttal was accepted): state both positions and give YOUR judgement of who is right and why.
4. **Open issues** — what still needs work, in priority order.
5. **Needs the real authors** — items that require new data, new experiments, or a decision only humans can make (collect `needs_human` items and anything the agents may have gotten wrong).
6. **Integrity check** — flag any new number, figure or reference introduced during revision that is not backed by a script in the rounds' analysis or that looks unverifiable.
Reply with one line: your decision."#,
        main = c.main_file,
    )
}

/// Short follow-up when an agent forgot the JSON file.
pub fn json_repair_prompt(md_file: &str, json_file: &str, schema_of: &str) -> String {
    let schema = if schema_of == "review" {
        REVIEW_SCHEMA
    } else {
        RESPONSE_SCHEMA
    };
    format!(
        "Read `{md_file}` in the current directory and write `{json_file}` containing the same content as JSON in exactly this shape (no other changes to any file):\n```json\n{schema}\n```"
    )
}
