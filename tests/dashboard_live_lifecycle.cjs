// SPDX-License-Identifier: Apache-2.0
// Lifecycle UI contract with a deterministic mock of the local API.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const root = path.join(__dirname, "../crates/aiseeu-cli/src");
const script = fs.readFileSync(path.join(root, "dashboard_live.js"), "utf8");
const html = fs.readFileSync(path.join(root, "dashboard_live.html"), "utf8");
const settle = () => new Promise(resolve => setImmediate(resolve));

async function testRole(role, team=false) {
  const nodes = new Map();
  const calls = [];
  class Element {
    constructor(id = "") {
      this.id = id; this.value = ""; this.hidden = false; this.disabled = false;
      this.dataset = {}; this.children = []; this.events = {}; this.text = "";
    }
    set textContent(value) { this.text = String(value); this.children = []; }
    get textContent() { return this.text + this.children.map(c => c.textContent).join(" "); }
    append(child) { this.children.push(child); if (child.id) nodes.set(child.id, child); }
    replaceChildren() { this.children = []; this.text = ""; }
    addEventListener(name, fn) { this.events[name] = fn; }
    emit(name) { this.events[name]?.(); }
    querySelector(selector) { return this.children.find(c => "." + c.className === selector); }
    scrollIntoView() {}
  }
  for (const match of html.matchAll(/id="([^"]+)"/g)) nodes.set(match[1], new Element(match[1]));
  const get = id => { assert(nodes.has(id), "Missing DOM element: " + id); return nodes.get(id); };
  const document = {getElementById: get, createElement: () => new Element()};
  const permissions = {role, can_manage: role === "owner" || role === "admin", can_preview: role !== "viewer",can_intelligence:role!=="viewer"};
  if (team) Object.assign(permissions,{identity_scope:"local_project_member",member_id:role==="owner"?"local-owner":"member-01",
    can_list_members:role==="owner"||role==="admin",can_manage_members:role==="owner",can_view_audit:role==="owner"||role==="admin"});
  const discovery = {
    integrations: [
      {integration: "openai", category: "provider", manifest: "package.json", suggested_connector: "openai"},
      {integration: "gemini", category: "provider", manifest: "pyproject.toml", suggested_connector: null}
    ],
    model_discovery: {
      references:[
        {model:"gpt-4o",provider_hint:"openai",file:"src/gateway.ts",line:12,language:"typescript"},
        {model:"gemini-3-pro-image-preview",provider_hint:"google",file:"image.py",line:3,language:"python"}
      ],
      coverage:{attempted_files:2,eligible_files:2,failed_files:0,excluded_generated_or_vendor_paths:0,partial:false},
      limitations:"Literal references only."
    },
    coverage: {manifest_attempts: 2, eligible_manifests: 2, manifest_failures: 0, partial: false},
    limitations: "Dependency hints only."
  };
  const status = {hub: {project: "pilot", revision: "a".repeat(40), connectors: [
    {id:"openai", name:"OpenAI", category:"AI provider", state:"not_configured_or_invalid",
     credential:"OPENAI_ADMIN_KEY", configured:true, lifecycle:{enabled:true}, settings_schema:[["remote_project","Project","text",""]]},
    {id:"google",name:"Google Cloud",category:"Billing",state:"not_configured_or_invalid",
     credential:"AISEEU_GOOGLE_ACCESS_TOKEN",configured:false}
  ]}, models:{columns:["Model"],rows:[],total:0,offset:0,next_offset:null}, permissions, offline:false};
  const fetch = async (url, request) => {
    assert.equal(url, "/api"); assert.equal(request.headers["X-AISeeU-Session"], "a".repeat(64));
    const data = JSON.parse(request.body); calls.push(data.op);
    let value;
    switch (data.op) {
      case "status": value=status; break;
      case "discover": value=discovery; break;
      case "intelligence": value={columns:["Callsite"],rows:[["generate"]],status:"owner_prepared_snapshot",total:1,offset:0,next_offset:null,coverage:null,limitations:"Saved only"};break;
      case "validate": value={message:"Validated locally"}; break;
      case "lifecycle_disable": assert(permissions.can_manage); status.hub.connectors[0].lifecycle.enabled=false;value={enabled:false};break;
      case "lifecycle_enable": assert(permissions.can_manage); status.hub.connectors[0].lifecycle.enabled=true;value={enabled:true};break;
      case "lifecycle_reconfigure": assert(permissions.can_manage);assert.equal(data.replacement.days,14);value={enabled:true};break;
      case "team_list": value={members:[{id:"member-02",role:"viewer",active:true,expired:false,expires_at:2000000000}]};break;
      case "team_audit": value={entries:[{seq:2,timestamp:1700000000,actor:"member-02",role:"viewer",action:"configure",target:null,outcome:"denied",correlation:1}],next_before:null};break;
      case "team_create": value={member_id:data.id,expires_at:2000000000,session_url:"http://127.0.0.1:1234/#"+"b".repeat(64)};break;
      default: throw Error("Unexpected operation " + data.op);
    }
    return {ok:true,json:async()=>value};
  };
  vm.runInNewContext(script,{document,fetch,location:{hash:"#"+"a".repeat(64),pathname:"/"},
    history:{replaceState(){}},confirm:()=>true});
  await settle(); await settle();
  assert.deepEqual(calls,permissions.can_list_members?["status","discover","team_list","team_audit"]:["status","discover"]);
  assert.equal(get("intelligence").hidden, role==="viewer");
  if (role!=="viewer") {
    get("intelligence-refresh").emit("click"); await settle(); await settle();
    assert.match(get("intelligence-rows").textContent,/generate/);
    assert.equal(calls.pop(),"intelligence");
  }
  assert.equal(get("team").hidden,!permissions.can_list_members);
  assert.equal(get("team-create-panel").hidden,!permissions.can_manage_members);
  if (team) assert.match(get("role-notice").textContent,/Project member:/);
  if (permissions.can_list_members) {
    assert.match(get("team-rows").children[0].textContent,/member-02.*viewer/);
    assert.match(get("audit-rows").children[0].textContent,/member-02.*denied/);
  }
  if (permissions.can_manage_members) {
    get("team-member-id").value="example";get("team-member-role").value="developer";
    get("team-create").emit("click");await settle();await settle();
    assert(calls.includes("team_create"));
    assert.equal(get("team-invite-panel").hidden,false);
    assert.match(get("team-invite").textContent,/127\.0\.0\.1/);
    get("team-clear-invite").emit("click");
    assert.equal(get("team-invite").textContent,"");
    assert.equal(get("team-invite-panel").hidden,true);
  }
  assert.equal(get("workspace").hidden,false);
  assert.match(get("session").textContent,new RegExp("Local role: "+role));
  assert.equal(get("builder").hidden,!permissions.can_preview);
  assert.equal(get("install").hidden,!permissions.can_manage);
  const connectorRows=get("connector-rows").children;
  assert.match(connectorRows[0].textContent,/Dependency hint/);
  assert.doesNotMatch(connectorRows[1].textContent,/Dependency hint/);
  const detected=get("discovery-rows").children;
  assert.equal(detected.length,2);
  const modelRows=get("detected-model-rows").children;
  assert.equal(modelRows.length,2);
  assert.equal(get("model-rows").children.length,0);
  assert.match(modelRows[0].textContent,/gpt-4o.*src\/gateway.ts/);
  assert.match(modelRows[1].textContent,/gemini-3-pro-image-preview/);
  get("detected-model-search").value="gemini";
  get("detected-model-search").emit("input");
  assert.equal(modelRows[0].hidden,true);
  assert.equal(modelRows[1].hidden,false);
  assert.match(detected[1].textContent,/No direct connector mapping/);
  const review=detected[0].children.at(-1).children[0];
  assert.equal(Boolean(review),permissions.can_manage);
  if (review) {
    review.emit("click");
    assert.equal(get("manage").hidden,false);
    assert.equal(get("manage-title").textContent,"OpenAI");
    assert.equal(get("lifecycle-disable").disabled,false);
    get("lifecycle-disable").emit("click");await settle();await settle();await settle();
    assert(calls.includes("lifecycle_disable"));
    // Re-open the current connector after refresh, then explicitly enable.
    get("connector-rows").children[0].children.at(-1).children[0].emit("click");
    assert.equal(get("sync").disabled,true);
    assert.equal(get("lifecycle-enable").disabled,false);
    get("lifecycle-enable").emit("click");await settle();await settle();await settle();
    assert(calls.includes("lifecycle_enable"));
    get("connector-rows").children[0].children.at(-1).children[0].emit("click");
    get("lifecycle-replacement").value=JSON.stringify({days:14});
    get("lifecycle-reconfigure").emit("click");await settle();await settle();await settle();
    assert(calls.includes("lifecycle_reconfigure"));

  }
  if (permissions.can_preview) {
    get("manifest").value=JSON.stringify({id:"custom-fixture"});
    get("validate").emit("click"); await settle();
    assert.equal(get("install").disabled,!permissions.can_manage);
  }
  get("rescan").emit("click"); await settle();
  assert.equal(calls.at(-1),"discover");
  assert(!calls.some(op=>["configure","install","sync","preflight"].includes(op)));
  if(!permissions.can_manage) assert(!calls.some(op=>op.startsWith("lifecycle_")));
}
(async()=>{
  for (const role of ["owner","admin","developer","viewer"]) {
    await testRole(role);
    await testRole(role,true);
  }
  console.log("Lifecycle UI roles, enable/disable/reconfigure and context contract passed.");
})().catch(error=>{console.error(error);process.exitCode=1;});
