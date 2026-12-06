#!/usr/bin/env node
// Starts an empty caatinga.artifacts.json, for deploying your own copy instead
// of reading the recorded testnet deploy. `ctg deploy` needs the file to exist
// and `ctg init` does not create it in an existing repo (FRICTION-LOG item 2).
// The recorded deploy stays in Git: `git checkout caatinga.artifacts.json`.
import { writeFileSync } from "node:fs";
writeFileSync(
  "caatinga.artifacts.json",
  JSON.stringify({ project: "radox-credit-lifecycle", networks: { testnet: { contracts: {}, dependencyGraph: {} } }, version: 2 }, null, 2) + "\n",
);
console.log("caatinga.artifacts.json is empty: the next ctg deploy starts from zero");
