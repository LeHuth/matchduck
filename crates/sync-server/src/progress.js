// Embedded in admin.html. Keep the package baseline separate from the event
// journal so an undo, a replay or a changed customer selection cannot double-count.
const customerKey = name => name.toLowerCase();
const isDecision = action => action === 'accept' || action === 'reject';
function focusBaseline(records) {
  const customers = new Map();
  for (const r of records) {
    if (!r.customer) continue;
    const key = customerKey(r.customer);
    if (!customers.has(key)) customers.set(key, {name:r.customer, rows:new Map()});
    // Same population as the desktop openReview queue, including skipped rows.
    if (r.status !== 'review') continue;
    const done = isDecision(r.decision) && (r.decided_by !== 'assistant' || !!r.confirmed);
    customers.get(key).rows.set(r.theater_id, {done, at:timeValue(r.decided_at)});
  }
  return new Map([...customers].sort((a,b)=>a[0].localeCompare(b[0])));
}

function focusTotals(baseline, events, settings, now) {
  const customers = new Map(), reviewers = new Map();
  const hourAgo = now - 3600000, today = new Date(now).setHours(0,0,0,0);
  let total=0, done=0, recent=0, lastTeam=0, imported=0;
  for (const [key, c] of baseline) {
    const pref = settings.get(key);
    if (pref && !pref.included) continue;
    customers.set(key, {key, name:c.name, assigned:pref?.reviewer, total:c.rows.size,
      done:0, last:0, actor:'', latest:new Map()});
    total += c.rows.size;
  }
  // The host sends journal entries in event-id order. A newer imported decision
  // takes precedence over an old team event for the same theater.
  for (const {e} of events) {
    const key = customerKey(e.customer), c = customers.get(key);
    if (!c) continue;
    const row = baseline.get(key).rows.get(e.theaterId);
    if (!row) continue;
    const at = timeValue(e.at);
    if (at < row.at) continue;
    const previous = c.latest.get(e.theaterId);
    const complete = isDecision(e.action);
    if (at > hourAgo && at <= now) recent += Number(complete) - Number(previous?.done ?? row.done);
    c.latest.set(e.theaterId, {done:complete, at, actor:e.actor});
    lastTeam = Math.max(lastTeam, at);
  }
  for (const c of customers.values()) {
    for (const [id, row] of baseline.get(c.key).rows) {
      const current = c.latest.get(id) ?? row;
      if (current.at > c.last) {
        c.last = current.at;
        c.actor = current.actor || 'Package';
      }
      if (!current.done) continue;
      c.done++;
      done++;
      if (!current.actor) { imported++; continue; }
      const name = current.actor;
      if (!reviewers.has(name)) reviewers.set(name, {name,done:0,today:0,last:0});
      const reviewer = reviewers.get(name);
      reviewer.done++;
      if (current.at >= today) reviewer.today++;
      reviewer.last = Math.max(current.at, reviewer.last);
    }
  }
  const remaining = total-done;
  const estimate = recent >= 3 && now-lastTeam <= 15*60000 && remaining > 0
    ? Math.ceil(remaining*60/recent) : null;
  return {customers:[...customers.values()],reviewers:[...reviewers.values()],imported,
    total, done, remaining, recent, estimate};
}

let baseline, preferences, presence=null, teamEnabled=false, catchingUp=true, progressTick='';
function setProgressData(records, settings) {
  baseline = focusBaseline(records);
  preferences = new Map(settings.map(p=>[customerKey(p.customer),p]));
}
function updateProgress(clients, enabled, more, changed) {
  const tick = JSON.stringify([clients?.map(c=>[c.name,c.customer]),enabled,more,Math.floor(Date.now()/60000)]);
  presence=clients;
  teamEnabled=enabled;
  catchingUp=more;
  if (tick!==progressTick || changed) renderProgress();
  progressTick=tick;
}
function completion(done,total) {
  return total ? (done===total ? 100 : Math.floor(100*done/total)) : 0;
}
function meter(done,total,label) {
  return `<progress value="${completion(done,total)}" max="100" aria-label="${escapeText(label)}"></progress>`;
}
function onlineBadge(active) {
  if (!presence) return '<span class="tag warn">Unknown</span>';
  return active ? '<span class="tag online">Online</span>' : '<small>Offline</small>';
}
function lastDecision(at) {
  return at ? escapeText(new Date(at).toLocaleString()) : '—';
}
function renderProgress() {
  if (!baseline || !$('remainingCount')) return;
  const t = focusTotals(baseline, live, preferences, Date.now());
  $('remainingCount').textContent = catchingUp ? '…' : fmt(t.remaining);
  if (tab!=='Progress') return;
  $('scope').textContent = t.customers.length+' of '+baseline.size+' customers';
  $('progressStatus').textContent = !presence ? 'Connection lost · showing last known progress'
    : catchingUp ? 'Loading decisions…' : !teamEnabled ? 'Team server off'
    : presence.length ? 'Live · '+presence.length+' connected' : 'No reviewers connected';
  const eta = t.estimate;
  const pace = !t.total ? '—' : !t.remaining ? 'Complete' : !presence?.length || !teamEnabled || catchingUp || !eta
    ? 'Paused' : (eta>=60 ? Math.floor(eta/60)+'h ' : '')+(eta%60)+'m';
  $('overview').innerHTML = `
    <div><strong class="metric">${fmt(t.remaining)} decisions to go</strong>
      ${meter(t.done,t.total,'Overall completion')}
      <small>${fmt(t.done)} of ${fmt(t.total)} decided · ${completion(t.done,t.total)}% complete</small></div>
    <div><small>Net decisions · last hour</small><strong class="metric">${fmt(t.recent)}</strong>
      <small>Across selected customers</small></div>
    <div><small>Estimated work left</small><strong class="metric">${pace}</strong>
      <small>${pace==='Paused' ? 'Waiting for recent team activity' : 'At the last hour’s pace'}</small></div>`;
  $('customers').innerHTML = !t.customers.length ? '<p>Choose customers to start tracking this patch.</p>' : `
    <table><thead><tr><th>Customer</th><th>Assigned to</th><th>Currently reviewing</th>
    <th>Progress</th><th class="number">Decided</th><th class="number">To go</th><th>Last activity</th></tr></thead>
    <tbody>${t.customers.map(c=>{
      const active=unique((presence||[]).filter(p=>customerKey(p.customer||'')===c.key).map(p=>p.name));
      return `<tr><td><strong>${escapeText(c.name)}</strong></td><td>${escapeText(c.assigned||'—')}</td>
        <td>${active.length ? '<span class="tag online">'+escapeText(active.join(', '))+'</span>' : presence ? '—' : 'Unknown'}</td>
        <td>${c.total ? '<div class="bar">'+meter(c.done,c.total,c.name)+'<span>'+completion(c.done,c.total)+'%</span></div>' : 'No reviews'}</td>
        <td class="number">${fmt(c.done)} / ${fmt(c.total)}</td>
        <td class="number remaining ${c.done===c.total?'complete':''}">${fmt(c.total-c.done)}</td>
        <td>${lastDecision(c.last)}<small>${escapeText(c.actor)}</small></td></tr>`;
    }).join('')}</tbody></table>`;
  $('reviewers').innerHTML = `<table><thead><tr><th>Reviewer</th><th>Connection</th><th class="number">Today</th>
    <th class="number">Total</th><th>Last decision</th></tr></thead><tbody>
    ${t.reviewers.sort((a,b)=>b.done-a.done).map(r=>`<tr><td>${escapeText(r.name)}</td>
      <td>${onlineBadge(presence?.some(p=>p.name===r.name))}</td><td class="number">${fmt(r.today)}</td>
      <td class="number">${fmt(r.done)}</td><td>${lastDecision(r.last)}</td></tr>`).join('')}
    <tr><td>Imported without a reviewer</td><td>—</td><td class="number">—</td><td class="number">${fmt(t.imported)}</td><td>—</td></tr>
    </tbody></table>`;
}

$('configure').onclick=()=>{
  const names=unique([...live.map(item=>item.e.actor),...(presence||[]).map(c=>c.name)]);
  $('reviewerNames').innerHTML=names.map(n=>`<option value="${escapeText(n)}"></option>`).join('');
  $('customerSettings').innerHTML=[...baseline].map(([key,c])=>{
    const pref=preferences.get(key);
    return `<tr><td><label><input type="checkbox" value="${escapeText(c.name)}" ${!pref||pref.included?'checked':''}>${escapeText(c.name)}</label></td>
      <td><input type="text" list="reviewerNames" maxlength="60" aria-label="Reviewer for ${escapeText(c.name)}" value="${escapeText(pref?.reviewer)}"></td></tr>`;
  }).join('');
  $('setupError').textContent='';
  $('customerDialog').showModal();
};
$('cancelSetup').onclick=()=>$('customerDialog').close();
for (const id of ['selectAll','selectNone']) $(id).onclick=()=>{
  for (const box of $('customerSettings').querySelectorAll('[type=checkbox]')) box.checked=id==='selectAll';
};
$('settingsForm').onsubmit=async event=>{
  event.preventDefault();
  const rows=Array.from($('customerSettings').rows,row=>{
    const [box,text]=row.querySelectorAll('input');
    return {customer:box.value,included:box.checked,reviewer:text.value.trim()};
  });
  $('saveSetup').disabled=true;
  try {
    const res=await fetch('/api/progress',{method:'POST',headers:{'Content-Type':'application/json','X-Matchduck':'1'},body:JSON.stringify(rows)});
    const saved=await res.json();
    if(!res.ok) throw Error(saved.error);
    preferences=new Map(saved.map(p=>[customerKey(p.customer),p]));
    renderProgress();
    $('customerDialog').close();
  } catch(error) {
    $('setupError').textContent='Could not save. '+error.message;
  } finally { $('saveSetup').disabled=false; }
};
