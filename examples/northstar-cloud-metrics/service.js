// SPDX-License-Identifier: Apache-2.0
// Fictional application source for project discovery; no network calls.
export function chooseModel(complexity) {
  return complexity === "high" ? "support-large" : "support-small";
}
