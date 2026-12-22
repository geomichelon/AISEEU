// SPDX-License-Identifier: Apache-2.0
// Exercise the offline dashboard handlers without a browser or network.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");

class Element {
  constructor(id = "") {
    this.id = id;
    this.value = "";
    this.textContent = "";
    this.hidden = false;
    this.disabled = false;
    this.dataset = {};
    this.events = {};
  }
  set value(value) { this._value = String(value); }
  get value() { return this._value; }
  addEventListener(name, fn) { this.events[name] = fn; }
  emit(name) { this.events[name]?.(); }
  append(child) { if (child.id) nodes.set(child.id, child); }
  querySelectorAll(selector) { return this[selector] || []; }
}
const nodes = new Map();
const node = id => {
  if (!nodes.has(id)) nodes.set(id, new Element(id));
  return nodes.get(id);
};
const mapping = {
  rows:"/data",event_id:"/id",scope:"/project",scope_value:"your-project",
  timestamp_ms:"/created_ms",provider:"example",model:"/model",status:"/status",
  success_values:["succeeded"],failure_values:["failed"],latency_ms:"/latency_ms",
  input_tokens:null,output_tokens:null,estimated_usd_micros:null,output_images:null,
  output_video_ms:null,output_audio_ms:null,compute_ms:null
};
const template = {
  schema:"aiseeu.connector-manifest.v1",id:"custom-example",driver:"https-json-map",
  endpoint:"https://example.invalid/events",credential_env:null,hours:1,
  query:{scope:"project",start_ms:"from_ms",end_ms:"to_ms"},pagination:null,mapping
};
node("template-https-json-map").value=JSON.stringify(template);
node("template-https-json").value=JSON.stringify(Object.fromEntries(Object.entries({...template,driver:"https-json"}).filter(([key])=>!["mapping","pagination","query"].includes(key))));
node("driver").value="https-json-map";
const one = new Element();one.textContent="Replicate";
const two = new Element();two.textContent="OpenAI";
node("connectors")["tbody tr"]=[one,two];
node("models")["tbody tr"]=[two];
const selected = new Element();selected.dataset.command="aiseeu connect replicate";
node("connectors")["input:checked"]=[selected];
const document = {getElementById:node,createElement:()=>new Element()};
const script = process.argv[2] || path.join(__dirname,"../crates/aiseeu-cli/src/dashboard.js");
vm.runInNewContext(fs.readFileSync(script,"utf8"),{document});
node("connectors-search").value="replicate";node("connectors-search").emit("input");
assert.equal(one.hidden,false);assert.equal(two.hidden,true);
assert.match(node("connection-plan").textContent,/aiseeu connect replicate/);
node("connector-id").value="custom-runpod";
node("endpoint").value="https://api.example.com/metrics";
node("preview-draft").emit("click");
assert.equal(JSON.parse(node("manifest-preview").value).mapping.rows,"/data");
assert.equal(node("download-draft").disabled,false);
node("builder").emit("input");
assert.equal(node("download-draft").disabled,true);
assert.equal(node("builder-plan").textContent,"");
node("credential-name").value="invalid-secret";
node("preview-draft").emit("click");
assert.match(node("builder-status").textContent,/environment variable/);
assert.equal(node("download-draft").disabled,true);
node("driver").value="https-json";node("driver").emit("change");
assert.equal(node("mapped-fields").hidden,true);
console.log("Offline dashboard handler tests passed.");
