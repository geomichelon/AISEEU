// SPDX-License-Identifier: Apache-2.0
"use strict";
(() => {
  const $ = id => document.getElementById(id);
  const set = (id, value) => { $(id).textContent = value; };
  const token = location.hash.slice(1);
  // Keep the secret only in memory, not in URLs, storage or DOM.
  history.replaceState(null, "", location.pathname);
  if (!/^[a-f0-9]{64}$/.test(token)) {
    set("session", "Reopen the session link printed in the terminal.");
    return;
  }
  let busy = false, selected = null, snapshot = null, page = null, validated = null;
  let discoveredIds = new Set();
  let auditBefore = null, intelligencePage = null;
  const api = async (data) => {
    const response = await fetch("/api", {
      method: "POST", credentials: "omit", cache: "no-store",
      headers: {"Content-Type":"application/json","X-AISeeU-Session":token},
      body: JSON.stringify(data)
    });
    const value = await response.json();
    if (!response.ok) throw Error(value.error || "Local operation failed");
    return value;
  };
  const run = async (target, op) => {
    if (busy) return;
    busy = true;
    try { await op(); }
    catch (error) { set(target, error.message); }
    finally { busy = false; }
  };
  const cell = (row, value) => {
    const td = document.createElement("td");
    td.textContent = String(value ?? "unknown");
    row.append(td);
    return td;
  };
  const states = {
    saved_snapshot:"Saved evidence", empty_snapshot:"Configured / empty",
    unavailable:"No valid snapshot", not_configured_or_invalid:"Not configured / invalid"
  };
  function renderModels(value) {
    page = value;
    $("model-head").replaceChildren();
    const row = document.createElement("tr");
    for (const label of value.columns) {
      const th = document.createElement("th"); th.textContent=label; row.append(th);
    }
    $("model-head").append(row);
    $("model-rows").replaceChildren();
    for (const values of value.rows) {
      const tr = document.createElement("tr");
      for (const value of values) cell(tr,value);
      $("model-rows").append(tr);
    }
    set("model-page", `${value.total} source groups · offset ${value.offset}`);
    $("prev").disabled = value.offset === 0;
    $("next").disabled = value.next_offset == null;
    filter("model-search","model-rows");
  }
  function filter(input, rows) {
    const query=$(input).value.toLowerCase();
    for (const row of $(rows).children) row.hidden=!row.textContent.toLowerCase().includes(query);
  }
  function renderHub(data) {
    snapshot=data;
    set("session", data.hub.project + " · " + data.hub.revision.slice(0,12) + " · Local role: " + data.permissions.role + (data.offline?" · Synthetic example, network disabled":""));
    $("builder").hidden=!data.permissions.can_preview;
    $("builder-link").hidden=!data.permissions.can_preview;
    $("add-link").hidden=!data.permissions.can_preview;
    if (!data.permissions.can_manage) $("manage").hidden=true;
    $("install").hidden=!data.permissions.can_manage;
    $("team").hidden=!data.permissions.can_list_members;
    $("team-link").hidden=!data.permissions.can_list_members;
    $("team-create-panel").hidden=!data.permissions.can_manage_members;
    if (!data.permissions.can_manage_members) clearInvite();
    set("role-notice",data.permissions.identity_scope==="local_project_member"?
      "Project member: "+data.permissions.member_id+" · Local credentials; role rechecked by the server on every request.":data.permissions.can_manage?"Local management session. Changes and provider requests require approval.":data.permissions.can_preview?"Developer session: draft and preview only; management is restricted.":"Viewer session: read-only saved evidence and discovery. This is a local capability, not an individual account.");
    $("intelligence").hidden=!data.permissions.can_intelligence;
    $("intelligence-link").hidden=!data.permissions.can_intelligence;
    if (!data.permissions.can_intelligence) clearIntelligence();
    $("workspace").hidden=false;
    $("connector-rows").replaceChildren();
    for (const item of data.hub.connectors) {
      const row=document.createElement("tr");
      row.dataset.connectorId=item.id;
      cell(row,item.name);cell(row,item.category);cell(row,states[item.state]||item.state);
      cell(row,discoveredIds.has(item.id)?"Dependency hint":"—").className="discovery-indicator";
      cell(row,item.credential);
      const action=cell(row,"");
      if (item.id !== "local" && data.permissions.can_manage) {
        const button=document.createElement("button");button.type="button";button.textContent="Manage";
        button.addEventListener("click",()=>manage(item));action.append(button);
      }
      $("connector-rows").append(row);
    }
    filter("search","connector-rows");
    renderModels(data.models);
    if (selected) {
      const item=data.hub.connectors.find(item=>item.id===selected.id);
      if (item) manage(item);
    }
  }
  async function refresh() { renderHub(await api({op:"status"})); }
  async function discover() {
    $("discovery-rows").replaceChildren();
    $("detected-model-rows").replaceChildren();
    set("detected-model-status","Scanning committed source files…");
    discoveredIds=new Set();
    for (const row of $("connector-rows").children) row.querySelector(".discovery-indicator").textContent="—";
    set("discovery-status","Scanning committed project…");
    let data;
    try { data=await api({op:"discover"}); }
    catch (error) {
      set("detected-model-status","Model discovery unavailable.");
      throw error;
    }
    renderDetectedModels(data.model_discovery);
    discoveredIds=new Set(data.integrations.map(hint=>hint.suggested_connector).filter(Boolean));
    for (const row of $("connector-rows").children) {
      row.querySelector(".discovery-indicator").textContent=discoveredIds.has(row.dataset.connectorId)?"Dependency hint":"—";
    }
    filter("search","connector-rows");
    for (const hint of data.integrations) {
      const row=document.createElement("tr");
      cell(row,hint.integration);cell(row,hint.category);cell(row,hint.manifest);
      cell(row,hint.suggested_connector ?? "No direct connector mapping");
      const action=cell(row,"");
      const item=snapshot.hub.connectors.find(item=>item.id===hint.suggested_connector);
      if (item && item.id!=="local" && snapshot.permissions.can_manage) {
        const button=document.createElement("button");button.type="button";button.textContent="Review setup";
        button.addEventListener("click",()=>{manage(item);$("manage").scrollIntoView({block:"start"});});
        action.append(button);
      }
      $("discovery-rows").append(row);
    }
    const coverage=data.coverage;
    set("discovery-status",`${data.integrations.length} dependency hints · ${coverage.manifest_attempts}/${coverage.eligible_manifests} manifest attempts · ${coverage.manifest_failures} failed${coverage.partial?" · Partial scan":""}. ${data.limitations}`);
  }
  function renderDetectedModels(value) {
    $("detected-model-rows").replaceChildren();
    if (!value) { set("detected-model-status","No model discovery result."); return; }
    for (const reference of value.references) {
      const row=document.createElement("tr");
      cell(row,reference.model);cell(row,reference.provider_hint);
      cell(row,reference.file);cell(row,reference.line);cell(row,reference.language);
      $("detected-model-rows").append(row);
    }
    const coverage=value.coverage;
    set("detected-model-status",`${value.references.length} references · ${coverage.attempted_files}/${coverage.eligible_files} eligible files attempted · ${coverage.failed_files} failed · ${coverage.excluded_generated_or_vendor_paths} generated/vendor paths excluded${coverage.partial?" · Partial scan":""}. ${value.limitations}`);
    filter("detected-model-search","detected-model-rows");
  }
  function clearInvite() {
    set("team-invite","");
    $("team-invite-panel").hidden=true;
  }
  function showInvite(value) {
    set("team-invite",value.session_url);
    $("team-invite-panel").hidden=false;
    set("team-status","Credential issued for "+value.member_id+". Expires in 24 hours.");
  }
  async function refreshMembers() {
    const data=await api({op:"team_list"});
    $("team-rows").replaceChildren();
    for (const member of data.members) {
      const row=document.createElement("tr");
      cell(row,member.id); cell(row,member.role);
      cell(row,!member.active?"Revoked":member.expired?"Expired":"Active");
      cell(row,member.active?new Date(member.expires_at*1000).toLocaleString():"—");
      const actions=cell(row,"");
      if (snapshot.permissions.can_manage_members && member.active) {
        const role=document.createElement("select");
        for (const name of ["viewer","developer","admin"]) {
          const option=document.createElement("option");option.value=name;option.textContent=name;role.append(option);
        }
        role.value=member.role;
        actions.append(role);
        const button=(label,handler)=>{
          const el=document.createElement("button");el.type="button";el.textContent=label;
          el.addEventListener("click",()=>run("team-status",handler));actions.append(el);
        };
        button("Set role",async()=>{
          clearInvite();
          if(!confirm("Change role for "+member.id+"?"))return;
          const result=await api({op:"team_set_role",id:member.id,role:role.value,approved:true});
          await refreshMembers();await loadAudit(null);set("team-status",result.message);
        });
        button("Rotate",async()=>{
          clearInvite();
          if(!confirm("Invalidate the previous credential and issue a new one for "+member.id+"?"))return;
          const result=await api({op:"team_rotate",id:member.id,approved:true});
          showInvite(result);await refreshMembers();await loadAudit(null);
        });
        button("Revoke",async()=>{
          clearInvite();
          if(!confirm("Revoke access for "+member.id+"?"))return;
          const result=await api({op:"team_revoke",id:member.id,approved:true});
          await refreshMembers();await loadAudit(null);set("team-status",result.message);
        });
      }
      $("team-rows").append(row);
    }
  }
  async function loadAudit(before) {
    const data=await api({op:"team_audit",before});
    $("audit-rows").replaceChildren();
    for (const entry of data.entries) {
      const row=document.createElement("tr");
      cell(row,new Date(entry.timestamp*1000).toLocaleString());cell(row,entry.actor);
      cell(row,entry.role);cell(row,entry.action);cell(row,entry.target??"—");
      cell(row,entry.outcome);cell(row,entry.correlation??entry.seq);
      $("audit-rows").append(row);
    }
    auditBefore=data.next_before;
    $("audit-older").disabled=auditBefore==null;
    set("audit-status",data.entries.length+" events · "+(before==null?"latest":"older"));
  }
  function manage(item) {
    if (!snapshot.permissions.can_manage) return;
    if (busy && selected && selected.id !== item.id) return;
    selected=item;
    $("manage").hidden=false;set("manage-title",item.name);
    set("credentials","Credential names: "+item.credential);
    $("settings").replaceChildren();
    const fields=item.settings_schema;
    $("save").disabled = !fields || item.configured;
    $("test").disabled = !item.configured;
    const enabled = item.lifecycle?.enabled !== false;
    $("sync").disabled = snapshot.offline || item.id==="google" || !item.configured || !enabled;
    $("test").disabled = !item.configured || !enabled;
    $("lifecycle-enable").disabled = !item.configured || enabled || item.lifecycle?.unavailable === true;
    $("lifecycle-disable").disabled = !item.configured || !enabled;
    $("lifecycle-reconfigure").disabled = !item.configured || item.lifecycle?.unavailable === true;
    $("lifecycle-replacement").value = "";
    set("lifecycle-state", !item.configured ? "Configure this connector first." :
      item.lifecycle?.unavailable ? "Lifecycle state unavailable; sync blocked." :
      (enabled ? "Enabled for explicit sync." : "Disabled; saved evidence retained.") +
      " Enabling or saving never starts sync.");
    if (item.id==="google") set("manage-status","Google query may incur charges; sync is restricted to the terminal.");
    else if (!fields) set("manage-status","Custom source: create/import a manifest below if not already installed.");
    else set("manage-status",item.configured?"Configuration saved. Check credentials or sync.":"Enter only non-secret scope settings.");
    if (fields && !item.configured) {
      for (const [key,label,kind,defaultValue] of fields) {
        const wrap=document.createElement("label");wrap.textContent=label;
        const input=document.createElement("input");input.id="setting-"+key;
        input.type=kind==="number"?"number":"text";input.maxLength=512;input.value=defaultValue;
        wrap.append(input);$("settings").append(wrap);
      }
    }
  }
  $("team-refresh").addEventListener("click",()=>run("team-status",async()=>{clearInvite();await refreshMembers();}));
  $("team-clear-invite").addEventListener("click",clearInvite);
  $("team-create").addEventListener("click",()=>run("team-status",async()=>{
    clearInvite();
    if (!snapshot.permissions.can_manage_members) return;
    const id=$("team-member-id").value.trim(), role=$("team-member-role").value;
    if (!/^[a-zA-Z0-9][a-zA-Z0-9_-]{0,47}$/.test(id)) throw Error("Invalid member ID.");
    if (!confirm("Issue a private 24-hour credential for "+id+"?")) return;
    const result=await api({op:"team_create",id,role,approved:true});
    showInvite(result);$("team-member-id").value="";await refreshMembers();await loadAudit(null);
  }));
  $("audit-latest").addEventListener("click",()=>run("audit-status",()=>loadAudit(null)));
  $("audit-older").addEventListener("click",()=>run("audit-status",async()=>{if(auditBefore!=null)await loadAudit(auditBefore);}));
  $("refresh").addEventListener("click",()=>run("session",refresh));
  $("rescan").addEventListener("click",()=>run("discovery-status",discover));
  $("search").addEventListener("input",()=>filter("search","connector-rows"));
  function clearIntelligence() {
    intelligencePage=null;
    $("intelligence-head").replaceChildren();
    $("intelligence-rows").replaceChildren();
    $("intelligence-prev").disabled=true;
    $("intelligence-next").disabled=true;
  }
  async function loadIntelligence(offset) {
    if (!snapshot?.permissions.can_intelligence) return;
    const view=$("intelligence-view").value || "callsites";
    clearIntelligence();
    set("intelligence-status","Loading prepared evidence…");
    const data=await api({op:"intelligence",view,offset});
    intelligencePage=data;
    const head=document.createElement("tr");
    for (const label of data.columns) {
      const th=document.createElement("th");th.textContent=label;head.append(th);
    }
    $("intelligence-head").append(head);
    for (const values of data.rows) {
      const row=document.createElement("tr");
      for (const value of values) cell(row,value);
      $("intelligence-rows").append(row);
    }
    const coverage=data.coverage?.map((v,i)=>data.coverage_columns[i]+": "+(v??"unknown")).join(" · ") || "No valid prepared snapshot.";
    set("intelligence-status",data.status+" · "+data.total+" rows · "+coverage+". "+data.limitations);
    $("intelligence-prev").disabled=data.offset===0;
    $("intelligence-next").disabled=data.next_offset==null;
  }
  $("intelligence-view").addEventListener("change",()=>run("intelligence-status",()=>loadIntelligence(0)));
  $("intelligence-refresh").addEventListener("click",()=>run("intelligence-status",()=>loadIntelligence(0)));
  $("intelligence-prev").addEventListener("click",()=>run("intelligence-status",()=>loadIntelligence(Math.max(0,(intelligencePage?.offset||0)-20))));
  $("intelligence-next").addEventListener("click",()=>run("intelligence-status",async()=>{if(intelligencePage?.next_offset!=null)await loadIntelligence(intelligencePage.next_offset);}));
  $("model-search").addEventListener("input",()=>filter("model-search","model-rows"));
  $("detected-model-search").addEventListener("input",()=>filter("detected-model-search","detected-model-rows"));
  $("prev").addEventListener("click",()=>run("session",async()=>renderModels(await api({op:"models",offset:Math.max(0,page.offset-50)}))));
  $("next").addEventListener("click",()=>run("session",async()=>{if(page.next_offset!=null)renderModels(await api({op:"models",offset:page.next_offset}));}));
  $("save").addEventListener("click",()=>run("manage-status",async()=>{
    if (!selected || !selected.settings_schema || selected.configured) return;
    const settings={};
    for (const [key,,kind] of selected.settings_schema) {
      const value=$("setting-"+key).value.trim();
      settings[key]=kind==="number"?Number(value):kind==="csv"?value.split(",").map(s=>s.trim()).filter(Boolean):value;
    }
    if (!confirm("Save non-secret settings for "+selected.name+" in this project?")) return;
    const value=await api({op:"configure",id:selected.id,settings,approved:true});
    await refresh();set("manage-status",value.message);
  }));
  $("test").addEventListener("click",()=>run("manage-status",async()=>{
    if (!selected || !confirm("Check local credentials for "+selected.name+"? No provider request.")) return;
    set("manage-status",(await api({op:"preflight",id:selected.id,approved:true})).message);
  }));
  $("sync").addEventListener("click",()=>run("manage-status",async()=>{
    if (!selected || !confirm("Authorize read-only provider retrieval for "+selected.name+"? API requests may incur charges.")) return;
    set("manage-status","Synchronizing selected source…");
    const value=await api({op:"sync",id:selected.id,approved:true});await refresh();set("manage-status",value.message);
  }));
  for (const action of ["enable", "disable"]) {
    $("lifecycle-"+action).addEventListener("click",()=>run("manage-status",async()=>{
      if (!selected || !selected.configured || !snapshot.permissions.can_manage) return;
      if (!confirm(action+" "+selected.name+"? Saved evidence is retained; no sync starts.")) return;
      await api({op:"lifecycle_"+action,id:selected.id,approved:true});
      await refresh();set("manage-status","Lifecycle state saved. No provider contacted.");
    }));
  }
  $("lifecycle-reconfigure").addEventListener("click",()=>run("manage-status",async()=>{
    if (!selected || !selected.configured || !snapshot.permissions.can_manage) return;
    const replacement=JSON.parse($("lifecycle-replacement").value);
    if (!confirm("Apply validated non-secret replacement for "+selected.name+"? No sync starts.")) return;
    await api({op:"lifecycle_reconfigure",id:selected.id,replacement,approved:true});
    await refresh();set("manage-status","Replacement saved. Historical evidence retained; sync requires approval.");
  }));
  function invalidate() {validated=null;$("install").disabled=true;}
  function showDraft(draft) {
    invalidate();
    $("manifest").value=JSON.stringify(draft,null,2);
    $("manifest-fields").replaceChildren();
    function fields(object,prefix) {
      for (const [key,value] of Object.entries(object)) {
        const path=prefix?prefix+"."+key:key;
        if (path==="schema" || path==="driver") continue;
        if (value !== null && typeof value==="object" && !Array.isArray(value)) {fields(value,path);continue;}
        if (path==="pagination" && value===null) continue;
        const label=document.createElement("label");label.textContent=path.replaceAll("_"," ");
        const input=document.createElement("input");input.type=typeof value==="number"?"number":"text";
        input.maxLength=512;input.value=Array.isArray(value)?value.join(", "):value??"";
        input.addEventListener("input",()=>{
          invalidate();
          const raw=input.value.trim();
          object[key]=typeof value==="number"?Number(raw):Array.isArray(value)?raw.split(",").map(s=>s.trim()).filter(Boolean):value===null?(raw||null):raw;
          $("manifest").value=JSON.stringify(draft,null,2);
        });
        label.append(input);$("manifest-fields").append(label);
      }
    }
    fields(draft,"");
  }
  $("manifest").addEventListener("input",()=>{invalidate();$("manifest-fields").replaceChildren();});
  $("template").addEventListener("click",()=>run("builder-status",async()=>{
    showDraft(await api({op:"template",id:$("custom-id").value.trim(),driver:$("driver").value}));
    set("builder-status","Review and adapt the Rust template before validation.");
  }));
  $("import").addEventListener("change",()=>run("builder-status",async()=>{
    invalidate();const file=$("import").files[0];if(!file)return;
    if(file.size>256*1024)throw Error("Manifest file too large.");
    showDraft(JSON.parse(await file.text()));
    set("builder-status","Imported for review only. Validate before installation.");
  }));
  $("validate").addEventListener("click",()=>run("builder-status",async()=>{
    invalidate();const text=$("manifest").value;
    const result=await api({op:"validate",manifest:JSON.parse(text)});
    if ($("manifest").value===text) {validated=text;$("install").disabled=!snapshot.permissions.can_manage;}
    set("builder-status",result.message);
  }));
  $("preview").addEventListener("click",()=>run("builder-status",async()=>{
    const value=await api({op:"preview",manifest:JSON.parse($("manifest").value),sample:JSON.parse($("sample").value)});
    set("builder-status",JSON.stringify(value,null,2));
  }));
  $("install").addEventListener("click",()=>run("builder-status",async()=>{
    if (!validated || validated!==$("manifest").value)throw Error("Validate current manifest first.");
    if (!confirm("Install this reviewed manifest locally? No provider request."))return;
    const value=await api({op:"install",manifest:JSON.parse(validated),approved:true});
    invalidate();await refresh();set("builder-status",value.message);
  }));
  run("session",async()=>{
    await refresh();
    try { await discover(); }
    catch (error) { set("discovery-status", "Discovery unavailable: "+error.message); }
    if(snapshot.permissions.can_list_members) {
      try { await refreshMembers();await loadAudit(null); }
      catch (error) { set("team-status",error.message); }
    }
  });
})();
