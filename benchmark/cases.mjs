import {paragraph} from "./paragraphs.mjs";
import {execFileSync} from "node:child_process";
import assert from "node:assert/strict";

const topics = [
  ["en", "config",
    ["Should we keep reading YAML files?", "keeping YAML"],
    ["Should we move the config file to a separate folder?", "moving the config file"],
    ["Should we reject unknown keys?", "rejecting unknown keys"]],
  ["en", "cache",
    ["Should we cache successful requests?", "caching successes"],
    ["Should we cache failed requests?", "caching failures"],
    ["Should we clear the cache on logout?", "clearing the cache at logout"]],
  ["en", "docs",
    ["Should we generate API docs?", "generating the API docs"],
    ["Should we publish the docs on each commit?", "publishing on every commit"],
    ["Should we keep old versions online?", "keeping older versions online"]],
  ["en", "mobile",
    ["Should we remember the last tab?", "remembering the last tab"],
    ["Should we open links in a new tab?", "opening links in a new tab"],
    ["Should we close inactive tabs?", "closing inactive tabs"]],
  ["fr", "export",
    ["On exporte les commentaires ?", "exporter les commentaires"],
    ["On exporte les pièces jointes ?", "exporter les pièces jointes"],
    ["On compresse le fichier final ?", "compresser le fichier final"]],
  ["fr", "logs",
    ["On garde les journaux locaux ?", "garder les journaux locaux"],
    ["On affiche les erreurs dans la console ?", "afficher les erreurs dans la console"],
    ["On supprime les journaux après un mois ?", "supprimer les journaux après un mois"]],
  ["fr", "search",
    ["La recherche doit-elle ignorer les accents ?", "ignorer les accents"],
    ["La recherche doit-elle ignorer la casse ?", "ignorer la casse"],
    ["On trie les résultats par date ?", "trier par date"]],
  ["fr", "build",
    ["On lance les tests sur Linux ?", "les tests sous Linux"],
    ["On lance les tests sur macOS ?", "les tests sous macOS"],
    ["On construit le paquet Windows ?", "la compilation du paquet Windows"]],
];

const fresh = [
  ["en", "images",
    ["Should we generate thumbnails?", "generating thumbnails"],
    ["Should we keep the original images?", "keeping the originals"],
    ["Should we convert uploads to WebP?", "converting uploads to WebP"]],
  ["en", "reports",
    ["Should we add a CSV download?", "adding a CSV download"],
    ["Should we include raw totals?", "including raw totals"],
    ["Should we email the report every week?", "a weekly email"]],
  ["fr", "editor",
    ["On active la sauvegarde automatique ?", "activer la sauvegarde automatique"],
    ["On affiche les numéros de ligne ?", "afficher les numéros de ligne"],
    ["On active le retour à la ligne automatique ?", "activer le retour à la ligne automatique"]],
  ["fr", "events",
    ["On affiche les événements passés ?", "afficher les événements passés"],
    ["On regroupe les événements par semaine ?", "regrouper les événements par semaine"],
    ["On ajoute un filtre par ville ?", "ajouter un filtre par ville"]],
];

// Twelve complete replies, with and without uncertainty. Twelve partial
// replies with one omission, in all three possible positions for each pair.
const patterns = [
  "YNU", "NUY", "UYN", "NYU", "UNY", "YUN", "YYN", "YNY", "NYY", "NNY", "NYN", "YNN",
  "YON", "YNO", "OYN", "NUO", "NOU", "ONU", "NYO", "NOY", "ONY", "UYO", "UOY", "OUY",
];

const binary = name => "./" + name + (process.platform === "win32" ? ".exe" : "");
export function* cases(validation = false) {
  const selected = validation ? fresh : topics;
  for (const [t, [lang, topic, ...items]] of selected.entries()) {
    const questions = items.map(([q]) => q);
    const fr = lang === "fr";
    const words = fr ? {Y:"Oui", N:"Non", U:"Pas sûr"} : {Y:"Yes", N:"No", U:"Not sure"};
    const prefix = fr ? {Y:"oui pour ", N:"non pour ", U:"j'hésite encore pour "}
                      : {Y:"yes to ", N:"no to ", U:"I'm not sure about "};
    for (const [p, gold] of patterns.entries()) {
      const active = [0,1,2].filter(i => gold[i] !== "O");
      const terse = active.map((i,k) => k ? words[gold[i]].toLowerCase() : words[gold[i]]).join(", ") + ".";
      // Reverse half of the initial named, numbered and paragraph replies.
      const reverse = !validation && (t + p) % 2 === 1;
      if (reverse) active.reverse();
      const clauses = active.map(i => prefix[gold[i]] + items[i][1]).join(", ");
      const prose = clauses[0].toUpperCase() + clauses.slice(1) + ".";
      const numbered = active.map(i => (i+1) + ". " + words[gold[i]] + ".").join(" ");
      const format = name => execFileSync(binary(name), [words.Y, words.N, ...questions.flatMap((q,i) =>
        [q, gold[i] === "O" ? "" : gold[i] === "U" ? "Not sure" : words[gold[i]]]
      )], {encoding:"utf8", windowsHide:true});
      const sheet = format("render");
      const previous = format("previous");
      if (topic === "config" && gold === "YON") {
        assert.equal(prose, "Yes to keeping YAML, no to rejecting unknown keys.");
        assert.equal(sheet, "Answers to your questions:\n- Q1. Should we keep reading YAML files? → Yes\n- Q2. Unanswered\n- Q3. Should we reject unknown keys? → No");
      }
      yield {lang, topic, questions, gold, reverse, replies:{terse, prose, numbered, previous, sheet, paragraph:paragraph(topic, gold, active)}};
    }
  }
}
