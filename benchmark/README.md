# Can a coding model match each answer to the right question?

[Leon PR #5](https://github.com/caillouc/leon/pull/5) · CONV-25 · [input generator](cases.mjs) · [paragraphs](paragraphs.mjs) · [prompt and inference](run.mjs) · [scoring](score.mjs)

The task is to recover three project decisions from one reply. The model sees the three numbered questions and the reply in every condition. Each decision is either yes, no, explicitly unsure or still open. A trial is exact only if all three decisions match in order.

## Validation on four new topics

After changing the placement of unanswered questions, I ran the same prompt on four new question sets about images, reports, an editor and events. All replies follow question order. Each set has 12 complete replies and 12 with one gap. [All 576 predictions](validation.jsonl) cover the same 96 scenarios six ways.

| Reply | Exact /96 | Complete /48 | Partial /48 | Decisions correct /288 | False yes /192 | Mean reply tokens |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Short unlabelled | 58 | **48** | 10 | 202 | 20 | 5.67 |
| Short sentence naming each topic | 59 | **48** | 11 | 215 | 16 | 24.00 |
| Paragraph with context | 33 | 26 | 7 | 184 | 21 | 51.07 |
| Manually numbered | 66 | 47 | 19 | 237 | 4 | 12.50 |
| Sheet with gaps listed at the end | 57 | 43 | 14 | 215 | 0 | 47.33 |
| **Sheet with gaps in place** | **84** | 43 | **41** | **276** | 0 | 46.83 |

The final sheet got 44/48 exact in English and 40/48 in French. It preserved the open decision in 43 of 48 partial replies. Against the paragraph, both got 32 cases right, only the sheet got 52 right, only the paragraph got one right and both missed 11. For complete replies, short phrases in order were cheaper and more accurate here. The advantage came mainly from gaps. Zero false approvals on this set offers no guarantee.

## How the format changed

[All 1,152 initial predictions](results.jsonl) cover 192 scenarios on eight other topics. The English and French sets each contribute half. Half of the named, numbered and paragraph replies give their decisions in reverse order. Short unlabelled replies and both sheets always follow question order.

| Reply | Exact /192 | Complete /96 | Partial /96 | False yes /384 | Mean reply tokens |
| --- | ---: | ---: | ---: | ---: | ---: |
| Short unlabelled | 117 | 96 | 21 | 40 | 5.67 |
| Short sentence naming each topic | 70 | 55 | 15 | 53 | 20.91 |
| Paragraph with context | 36 | 29 | 7 | 48 | 56.61 |
| Manually numbered | 69 | 48 | 21 | 32 | 12.50 |
| Sheet with gaps listed at the end | 99 | 80 | 19 | 2 | 46.50 |
| Sheet with gaps in place | 160 | 80 | 80 | 0 | 46.00 |

I ran the first four formats and the earlier sheet, examined failures and then ran the revised sheet. The earlier sheet put unanswered numbers after the list. That moved later answers up a line. Keeping an explicit gap in place improved partial matches from 19 to 80. The example in the screenshots is the `config` case with expected decisions `YON`. The final sheet yielded `YON`, the earlier sheet `YNU`, the short sentence `YNU` and the paragraph `NUO`.

## Method and limits

- Each question set uses 24 fixed answer patterns. These synthetic combinations share templates. Even the validation topics reuse the patterns. Treat counts as descriptive. They do not estimate success rates for real users.
- The short sentence names each decision. The paragraph uses a topic-specific introduction and independently worded sentences for each choice. Numbered replies give the question number and choice. Short unlabelled replies omit gaps entirely, so “Yes, no” can mean three different things. That condition measures ambiguity. The other formats retain the mapping.
- Both sheets come directly from Leon’s Rust `answers_message` via [render.rs](render.rs). The sheet retains the built-in English “Not sure” even for French questions. The yes and no choices follow the question language. The revised sheet uses the text “Unanswered” for an open question.
- Each prediction starts with an empty sequence and a fresh chat session. The model never sees the format label, expected answers or any other trial. The fixed grammar limits output to three space-separated codes. `Y` means yes, `N` no, `U` explicitly unsure and `O` open. Scoring removes the spaces. A false yes is a predicted Y for any non-Y decision. Tokens count the reply alone, using the local model tokenizer. Tool definitions, tool calls, questions, system prompt and output are excluded.
- One local quantized coding model, one prompt, no tools. This measures extraction, including the ability to follow the output grammar. It does not measure live agent behavior, coding quality, speed, total inference cost or how long users take to answer. Model, prompt and hardware changes can affect results. No real conversations or hosted coding accounts were used.

## Reproduce

From this folder, score the published rows with Node.js alone.

```sh
node score.mjs results.jsonl
node score.mjs validation.jsonl
```

To verify every input, use a checkout containing both PR commits. Run these commands in Bash or Git Bash with `LEON` pointing to that checkout. [Earlier formatter](https://github.com/Palladiumdium46/leon/blob/3a69f492515d522d9411d0979f47031da44c68d2/crates/leon-domain/src/asked.rs) · [final formatter](https://github.com/Palladiumdium46/leon/blob/47c38bfac08e0e6c0ee33d641309282b473b4b7a/crates/leon-domain/src/asked.rs)

```sh
git -C "$LEON" show 3a69f492515d522d9411d0979f47031da44c68d2:crates/leon-domain/src/asked.rs > asked.rs
rustc --edition 2024 -O render.rs --crate-name previous
git -C "$LEON" show 47c38bfac08e0e6c0ee33d641309282b473b4b7a:crates/leon-domain/src/asked.rs > asked.rs
rustc --edition 2024 -O render.rs
node score.mjs results.jsonl --verify
node score.mjs validation.jsonl --verify
```

For inference I used Windows, an RTX 5080, Vulkan, Node.js 24.18.0, Rust 1.100.0 and node-llama-cpp 3.22.5. The local model was [Qwen2.5-Coder-7B-Instruct Q4_K_M](https://huggingface.co/Qwen/Qwen2.5-Coder-7B-Instruct-GGUF/resolve/13fb94bfda8c8cf22497dc57b78f391a9acb426a/qwen2.5-coder-7b-instruct-q4_k_m.gguf) with SHA-256 `509287f78cb4d4cf6b3843734733b914b2c158e43e22a7f4bf5e963800894d3c`. Download the weights separately and set `MODEL` to the GGUF file path. After setup inference is local. The script uses the prebuilt binary, temperature 0, seed 42, context 1,024 and a 16-token output limit.

```sh
npm ci --ignore-scripts --no-audit --no-fund
node run.mjs "$MODEL" fresh-initial.jsonl vulkan initial
node run.mjs "$MODEL" fresh-validation.jsonl vulkan validation
node score.mjs fresh-initial.jsonl --verify
node score.mjs fresh-validation.jsonl --verify
```

The runner refuses to overwrite a file. It runs all six formats together. The original initial runs were joined by topic, decision pattern and format. The validation run used this combined runner.
