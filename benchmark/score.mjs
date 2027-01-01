import {readFileSync} from "node:fs";
import assert from "node:assert/strict";
import {cases} from "./cases.mjs";

const rows = readFileSync(process.argv[2] ?? "results.jsonl", "utf8").trim().split("\n").map(line => JSON.parse(line));
const formats = ["terse", "prose", "paragraph", "numbered", "previous", "sheet"];
const validation = rows.some(r => r.topic === "images");
const size = validation ? 96 : 192;
assert.equal(rows.length, size * formats.length);
const trials = new Map();
for (const row of rows) {
  assert.match(row.prediction, /^[YNUO]{3}$/);
  assert(Number.isInteger(row.tokens) && row.tokens > 0);
  assert(formats.includes(row.format));
  const key = row.topic + "/" + row.gold;
  if (!trials.has(key)) trials.set(key, {});
  const trial = trials.get(key);
  assert(!trial[row.format]);
  trial[row.format] = row;
}
assert.equal(trials.size, size);
for (const trial of trials.values()) {
  const {questions, lang, reverse} = trial.sheet;
  for (const fmt of formats) {
    assert.deepEqual(trial[fmt].questions, questions);
    assert.equal(trial[fmt].lang, lang);
    assert.equal(trial[fmt].reverse, reverse);
  }
}
if (process.argv.includes("--verify")) {
  for (const {replies, ...item} of cases(validation)) {
    for (const [format, reply] of Object.entries(replies)) {
      const {tokens, prediction, ...actual} = trials.get(item.topic + "/" + item.gold)[format];
      assert.deepEqual(actual, {...item, format, reply});
    }
  }
  console.log("All logged inputs match the generators.");
}

function scores(sample) {
  let exact = 0, correct = 0, falseYes = 0, nonYes = 0, leftOpen = 0, open = 0, tokens = 0;
  const inputs = new Set();
  for (const {questions, reply, prediction, gold, tokens:n} of sample) {
    inputs.add(JSON.stringify([questions,reply]));
    exact += Number(prediction === gold);
    tokens += n;
    for (const [i, expected] of [...gold].entries()) {
      correct += Number(prediction[i] === expected);
      nonYes += Number(expected !== "Y");
      falseYes += Number(expected !== "Y" && prediction[i] === "Y");
      open += Number(expected === "O");
      leftOpen += Number(expected === "O" && prediction[i] === "O");
    }
  }
  return {cases:sample.length, distinct:inputs.size, exact, correct, falseYes, nonYes, leftOpen, open,
    avgReplyTokens:(tokens / sample.length).toFixed(2)};
}

for (const [name, select] of Object.entries({
  all: () => true,
  complete: r => !r.gold.includes("O"),
  partial: r => r.gold.includes("O"),
  en: r => r.lang === "en",
  fr: r => r.lang === "fr",
  forward: r => !r.reverse,
  reversed: r => r.reverse,
})) {
  if (!rows.some(select)) continue;
  console.log(name);
  console.table(Object.fromEntries(formats.map(f => [f, scores(rows.filter(r => r.format === f && select(r)))])));
}
for (const fmt of formats.slice(0, -1)) {
  const counts = {both:0, sheetOnly:0, baselineOnly:0, neither:0};
  for (const trial of trials.values()) {
    const sheet = trial.sheet.prediction === trial.sheet.gold;
    const baseline = trial[fmt].prediction === trial.sheet.gold;
    counts[sheet ? (baseline ? "both" : "sheetOnly") : (baseline ? "baselineOnly" : "neither")]++;
  }
  console.log(fmt, counts);
}
