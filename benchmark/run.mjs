import {getLlama, LlamaChatSession} from "node-llama-cpp";
import {appendFileSync, writeFileSync} from "node:fs";
import assert from "node:assert/strict";
import {cases} from "./cases.mjs";

const systemPrompt = [
  "You are a coding assistant recording the user's decisions before changing code.",
  "For each original question in order, classify the reply.",
  "Y = yes, N = no, U = explicitly unsure, O = open (no answer or unclear which question was answered).",
  "Do not infer approval. Return just three letters separated by spaces, one per question."
].join(" ");
const [modelPath, file, gpu = "vulkan", suite = "initial"] = process.argv.slice(2);
assert(modelPath && file, "node run.mjs <local.gguf> <new.jsonl> [vulkan|cuda|cpu] [initial|validation]");
assert(["initial", "validation"].includes(suite));
const data = [...cases(suite === "validation")];
const llama = await getLlama({gpu:gpu === "cpu" ? false : gpu, build:"never"});
try {
  const model = await llama.loadModel({modelPath});
  const context = await model.createContext({contextSize:1024});
  const sequence = context.getSequence();
  const grammar = await llama.createGrammar({
    grammar:'root ::= code " " code " " code\ncode ::= "Y" | "N" | "U" | "O"'
  });
  console.log({gpu:llama.gpu, layers:model.gpuLayers});
  writeFileSync(file, "", {flag:"wx"});
  let count = 0;
  for (const {replies, ...item} of data) {
    const questions = item.questions.map((q,i) => (i+1) + ". " + q).join("\n");
    for (const [format, reply] of Object.entries(replies)) {
      const prompt = "Questions\n" + questions + "\n\nUser reply\n" + reply;
      await sequence.clearHistory();
      const session = new LlamaChatSession({contextSequence:sequence, systemPrompt});
      const answer = await session.prompt(prompt, {temperature:0, seed:42, maxTokens:16, grammar});
      session.dispose({disposeSequence:false});
      assert.match(answer, /^[YNUO] [YNUO] [YNUO]$/);
      const prediction = answer.replaceAll(" ", "");
      const tokens = model.tokenize(reply).length;
      appendFileSync(file, JSON.stringify({...item, format, reply, prediction, tokens}) + "\n");
    }
    if (++count % 12 === 0) console.log(count, "/", data.length);
  }
  await context.dispose();
  await model.dispose();
} finally {
  await llama.dispose();
}
