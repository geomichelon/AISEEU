// SPDX-License-Identifier: Apache-2.0
"use strict";
(() => {
  const byId = (id) => document.getElementById(id);
  const text = (id) => byId(id).value.trim();
  const set = (id, message) => { byId(id).textContent = message; };
  for (const key of ["connectors", "models"]) {
    const input = byId(key + "-search");
    if (!input) continue;
    input.addEventListener("input", () => {
      const query = input.value.toLowerCase();
      for (const row of byId(key).querySelectorAll("tbody tr")) {
        row.hidden = !row.textContent.toLowerCase().includes(query);
      }
    });
  }
  const plan = () => {
    const commands = [...byId("connectors").querySelectorAll("input:checked")]
      .map((checkbox) => checkbox.dataset.command);
    set("connection-plan", commands.join("\n") || "Select sources to prepare a terminal plan.");
  };
  byId("connectors").addEventListener("change", plan);
  plan();

  const mappingFields = {
    rows: "Record array pointer", event_id: "Unique event ID pointer",
    scope: "Remote project pointer", scope_value: "Approved remote project ID",
    timestamp_ms: "Timestamp pointer (Unix milliseconds)", provider: "Provider label",
    model: "Model pointer", status: "Status pointer (optional)",
    success_values: "Success values (comma separated)", failure_values: "Failure values (comma separated)",
    latency_ms: "Latency pointer (ms)", input_tokens: "Input tokens pointer",
    output_tokens: "Output tokens pointer", estimated_usd_micros: "Estimated USD micros pointer",
    output_images: "Image count pointer", output_video_ms: "Video milliseconds pointer",
    output_audio_ms: "Audio milliseconds pointer", compute_ms: "Compute milliseconds pointer"
  };
  const mapping = byId("mapping");
  for (const [key, label] of Object.entries(mappingFields)) {
    const wrap = document.createElement("label");
    wrap.textContent = label;
    const input = document.createElement("input");
    input.id = "map-" + key;
    input.maxLength = 256;
    wrap.append(input);
    mapping.append(wrap);
  }
  const template = (driver) => JSON.parse(byId("template-" + driver).value);
  const populate = (draft) => {
    byId("driver").value = draft.driver;
    byId("connector-id").value = draft.id;
    byId("endpoint").value = draft.endpoint;
    byId("credential-name").value = draft.credential_env ?? "";
    byId("hours").value = draft.hours;
    const mapped = draft.driver === "https-json-map";
    byId("mapped-fields").hidden = !mapped;
    if (mapped) {
      for (const key of Object.keys(mappingFields)) {
        const value = draft.mapping[key];
        byId("map-" + key).value = Array.isArray(value) ? value.join(",") : value ?? "";
      }
      for (const key of ["scope", "start_ms", "end_ms"]) {
        byId("query-" + key).value = draft.query[key];
      }
      byId("cursor").value = draft.pagination?.cursor ?? "";
      byId("cursor-param").value = draft.pagination?.parameter ?? "";
      byId("max-pages").value = draft.pagination?.max_pages ?? 3;
    }
  };
  const reset = () => populate(template(text("driver")));
  const stringOrNull = (id) => text(id) || null;
  const draftFromForm = () => {
    const id = text("connector-id");
    if (!/^custom-[a-z][a-z0-9-]{0,40}$/.test(id)) throw Error("Use custom- followed by a lowercase name.");
    const endpoint = text("endpoint");
    if (!/^https:\/\/[a-z0-9.-]+\/[a-zA-Z0-9_./-]+$/.test(endpoint) || endpoint.includes("example.invalid")) {
      throw Error("Enter a real HTTPS endpoint without credentials, port or query.");
    }
    const credential = stringOrNull("credential-name");
    if (credential && !/^AISEEU_CUSTOM_[A-Z0-9_]+_TOKEN$/.test(credential)) throw Error("Use an environment variable name AISEEU_CUSTOM_*_TOKEN, never an API key.");
    const hours = Number(text("hours"));
    if (!Number.isInteger(hours) || hours < 1 || hours > 24) throw Error("Window must be 1–24 hours.");
    const draft = template(text("driver"));
    Object.assign(draft, {id, endpoint, credential_env: credential, hours});
    if (draft.driver === "https-json-map") {
      for (const key of Object.keys(mappingFields)) {
        draft.mapping[key] = ["success_values", "failure_values"].includes(key)
          ? text("map-" + key).split(",").map(v => v.trim()).filter(Boolean)
          : stringOrNull("map-" + key);
      }
      for (const key of ["scope", "start_ms", "end_ms"]) draft.query[key] = text("query-" + key);
      const pages = Number(text("max-pages"));
      if (text("cursor") && (!Number.isInteger(pages) || pages < 1 || pages > 5)) throw Error("Page limit must be 1–5.");
      draft.pagination = text("cursor") ? {cursor: text("cursor"), parameter: text("cursor-param"), max_pages: pages} : null;
    }
    return draft;
  };
  byId("driver").addEventListener("change", reset);
  let preview = null;
  const invalidate = () => {
    preview = null;
    byId("download-draft").disabled = true;
    byId("manifest-preview").value = "";
    set("builder-status", "Preview the current draft before exporting.");
    set("builder-plan", "");
  };
  byId("builder").addEventListener("input", invalidate);
  byId("builder").addEventListener("change", invalidate);
  byId("preview-draft").addEventListener("click", () => {
    invalidate();
    try {
      const draft = draftFromForm();
      preview = JSON.stringify(draft, null, 2);
      byId("manifest-preview").value = preview;
      byId("download-draft").disabled = false;
      set("builder-status", "Draft only, not validated or connected. Download and validate with the Rust CLI or MCP.");
      set("builder-plan", "aiseeu connector validate " + draft.id + ".json\naiseeu connector install " + draft.id + ".json\n# After review, explicitly install:\naiseeu connector install " + draft.id + ".json --apply\naiseeu sync " + draft.id);
    } catch (error) { set("builder-status", error.message); }
  });
  byId("download-draft").addEventListener("click", () => {
    if (!preview) return;
    const blob = new Blob([preview + "\n"], {type: "application/json"});
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = JSON.parse(preview).id + ".json";
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  });
  reset();
  invalidate();
})();
